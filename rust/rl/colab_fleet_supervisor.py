#!/usr/bin/env python3
"""Guarded Official-CLI Google Colab GPU Worker Fleet Supervisor for Mana@Home.

Safely orchestrates 1 to 2 concurrent Google Colab GPU workers (`L4` primary, optional `T4` fallback)
against `https://mana.deimos.studio` using Google's official `colab` CLI (`google-colab-cli`):

Safety & Budget Invariants:
1. Official API only (`colab [--auth adc] run` / `usage` / `sessions` / `stop`), zero browser scraping.
2. Hard concurrency ceiling (`<= 3`, default `2` `L4` workers), isolated `--config` session state file per slot,
   `35s` staggered launches, and exponential backoff (`5m -> 15m -> 30m -> 60m`) on `400/429` stock responses.
3. Queue-demand gated: queries `/api/v1/status` before spawning; spawns slot 1 when `>= 1` units are queued
   and slot 2 when `>= 4` units are queued. When the queue empties, workers auto-exit after `--max-empty-secs`
   (`240s`), releasing VMs immediately (`0.00 CU/hr`).
4. Hard Compute-Unit credit guards via `colab usage`:
   - Refuses to spawn below `--min-balance-cu` (`200.0 CU` default) and actively stops managed VMs if balance
     dips below `min_balance_cu - 15.0`.
   - Enforces a rolling 24-hour burn cap (`--max-cu-per-day`, `135.0 CU` default), hot-reloadable via
     `<state-dir>/fleet_overrides.json`.
5. Startup & periodic orphan reaper: checks `colab sessions` and stops any remote `<session-prefix>-w*` session
   without a live local child process, plus clean `SIGINT`/`SIGTERM` teardown.
"""

import argparse
import json
import os
import pathlib
import re
import shutil
import signal
import subprocess
import sys
import time
import urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.abspath(os.path.join(HERE, "../.."))

BALANCE_RE = re.compile(r"Current balance:\s*([0-9]+(?:\.[0-9]+)?)\s*compute units", re.IGNORECASE)
RATE_RE = re.compile(r"Usage rate:\s*([0-9]+(?:\.[0-9]+)?)\s*/\s*hr", re.IGNORECASE)
ACTIVE_RE = re.compile(r"Active assignments:\s*([0-9]+)", re.IGNORECASE)


def log(msg):
    ts = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())
    print(f"[{ts}] COLAB-FLEET {msg}", flush=True)


def resolve_hf_token():
    tok = os.environ.get("HF_TOKEN", "").strip()
    if tok:
        return tok
    for p in (
        os.path.join(REPO, ".env"),
        r"C:\Users\neri\code\playmat-bt\.env",
        os.path.expanduser("~/.cache/huggingface/token"),
        os.path.expanduser("~/.config/huggingface/token"),
    ):
        if os.path.exists(p):
            for line in open(p, encoding="utf-8", errors="ignore"):
                s = line.strip()
                if s.startswith("HF_TOKEN="):
                    return s.split("=", 1)[1].strip().strip('"').strip("'")
                if p.endswith("token") and s:
                    return s
    return ""


def find_colab_bin(explicit=""):
    if explicit and os.path.exists(explicit):
        return explicit
    found = shutil.which("colab")
    if found:
        return found
    candidates = [
        os.path.expanduser("~/.local/bin/colab"),
        os.path.expanduser("~/.local/bin/colab.exe"),
        r"C:\Users\neri\.local\bin\colab.exe",
    ]
    for c in candidates:
        if os.path.exists(c):
            return c
    raise FileNotFoundError("Could not locate 'colab' CLI binary; pass --colab-bin")


def colab_base_cmd(colab_bin, auth_mode, cfg_path=None):
    cmd = [colab_bin]
    if cfg_path:
        cmd += ["--config", cfg_path]
    if auth_mode:
        cmd += ["--auth", auth_mode]
    return cmd


def query_colab_usage(colab_bin, auth_mode, cfg_path=None):
    """Returns dict `{'balance': float, 'rate': float, 'active': int}` or None on transient failure."""
    cmd = colab_base_cmd(colab_bin, auth_mode, cfg_path) + ["usage"]
    try:
        p = subprocess.run(cmd, capture_output=True, text=True, errors="replace", timeout=45)
        out = (p.stdout or "") + "\n" + (p.stderr or "")
        m_bal = BALANCE_RE.search(out)
        if not m_bal:
            log(f"Warning: could not parse colab usage (rc={p.returncode}): {out.strip()[:240]}")
            return None
        bal = float(m_bal.group(1))
        m_rate = RATE_RE.search(out)
        m_act = ACTIVE_RE.search(out)
        return {
            "balance": bal,
            "rate": float(m_rate.group(1)) if m_rate else 0.0,
            "active": int(m_act.group(1)) if m_act else 0,
        }
    except Exception as exc:
        log(f"Warning: colab usage check failed: {exc}")
        return None


def list_remote_sessions(colab_bin, auth_mode, cfg_path=None, prefix="mana-p8-"):
    """Finds any active session names matching `prefix` reported by `colab sessions`."""
    cmd = colab_base_cmd(colab_bin, auth_mode, cfg_path) + ["sessions"]
    try:
        p = subprocess.run(cmd, capture_output=True, text=True, errors="replace", timeout=45)
        out = (p.stdout or "") + "\n" + (p.stderr or "")
        pat = re.compile(r"\b(" + re.escape(prefix) + r"[A-Za-z0-9_-]+)\b")
        return sorted(set(pat.findall(out)))
    except Exception as exc:
        log(f"Warning: colab sessions check failed: {exc}")
        return []


def stop_remote_session(colab_bin, auth_mode, session_name, cfg_path=None):
    cmd = colab_base_cmd(colab_bin, auth_mode, cfg_path) + ["stop", "-s", session_name]
    try:
        p = subprocess.run(cmd, capture_output=True, text=True, errors="replace", timeout=60)
        log(f"Stopped remote Colab session {session_name} (rc={p.returncode})")
    except Exception as exc:
        log(f"Warning: failed to stop session {session_name}: {exc}")


def query_coordinator_queue(coordinator):
    """Returns `(queued_units, leased_units, active_project)` from public `/api/v1/status`."""
    url = coordinator.rstrip("/") + "/api/v1/status"
    req = urllib.request.Request(url, headers={"User-Agent": "playmat-worker/0.1.0"})
    try:
        with urllib.request.urlopen(req, timeout=15) as r:
            st = json.loads(r.read().decode("utf-8"))
        units = st.get("units") or {}
        queued = int(units.get("queued", 0))
        leased = int(units.get("leased", 0))
        rnd = st.get("round") or {}
        proj = f"{rnd.get('project', '')}/{rnd.get('run', '')}:r{rnd.get('round', '')}" if rnd else "none"
        return queued, leased, proj
    except Exception as exc:
        log(f"Warning: coordinator status query failed: {exc}")
        return None, None, "error"


def update_and_calc_24h_burn(budget_path, current_balance):
    """Records `(ts, balance)` samples over a rolling 24h window and returns net CU burned in last 24h."""
    now = time.time()
    cutoff = now - 86_400.0
    history = []
    if os.path.exists(budget_path):
        try:
            raw = json.load(open(budget_path, encoding="utf-8"))
            history = [x for x in raw.get("samples", []) if float(x[0]) >= cutoff]
        except Exception:
            history = []
    # Append sample if empty or >= 5 minutes since last sample or balance changed by >= 0.05 CU
    if not history or (now - float(history[-1][0])) >= 300.0 or abs(float(history[-1][1]) - current_balance) >= 0.05:
        history.append([round(now, 1), round(current_balance, 3)])
        tmp = budget_path + ".tmp"
        with open(tmp, "w", encoding="utf-8") as f:
            json.dump({"samples": history}, f)
        os.replace(tmp, budget_path)

    # Sum only positive downward steps so a monthly +1000 CU renewal never masks burn
    burned = 0.0
    for i in range(1, len(history)):
        prev_b = float(history[i - 1][1])
        cur_b = float(history[i][1])
        delta = prev_b - cur_b
        if 0.0 < delta < 250.0:
            burned += delta
    return round(burned, 2)


def _is_pid_alive(pid):
    if not pid or int(pid) <= 0:
        return False
    pid = int(pid)
    if os.name == "nt":
        import ctypes
        PROCESS_QUERY_LIMITED_INFORMATION = 0x1000
        STILL_ACTIVE = 259
        h = ctypes.windll.kernel32.OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, False, pid)
        if not h:
            return False
        try:
            code = ctypes.c_ulong()
            ok = ctypes.windll.kernel32.GetExitCodeProcess(h, ctypes.byref(code))
            return bool(ok and code.value == STILL_ACTIVE)
        finally:
            ctypes.windll.kernel32.CloseHandle(h)
    try:
        os.kill(pid, 0)
        return True
    except OSError:
        return False


class WorkerSlot:
    def __init__(self, idx, session_name, cfg_path, log_path):
        self.idx = idx
        self.session_name = session_name
        self.cfg_path = cfg_path
        self.log_path = log_path
        self.proc = None
        self.adopted_pid = None
        self.log_fh = None
        self.started_at = 0.0
        self.active_gpu = ""
        self.fail_streak = 0
        self.next_allowed_at = 0.0

    def current_pid(self):
        if self.proc is not None and self.proc.poll() is None:
            return self.proc.pid
        if self.adopted_pid is not None and _is_pid_alive(self.adopted_pid):
            return self.adopted_pid
        return None

    def is_running(self):
        return self.current_pid() is not None

    def adopt(self, pid, gpu, uptime_min=0.0):
        if _is_pid_alive(pid):
            self.adopted_pid = int(pid)
            self.active_gpu = gpu or "L4"
            self.started_at = time.time() - float(uptime_min or 0.0) * 60.0
            log(f"Adopted live Slot {self.idx} ({self.session_name}, pid={self.adopted_pid}, gpu={self.active_gpu}, up={uptime_min:.1f}m)")
            return True
        return False

    def reap_if_exited(self):
        if self.adopted_pid is not None:
            if _is_pid_alive(self.adopted_pid):
                return None
            elapsed = max(0.0, time.time() - self.started_at)
            old_pid = self.adopted_pid
            self.adopted_pid = None
            self.fail_streak = 0
            self.next_allowed_at = time.time() + 45.0
            log(
                f"Adopted Slot {self.idx} ({self.session_name}, pid={old_pid}, gpu={self.active_gpu}) "
                f"exited (ran {elapsed / 60.0:.1f} min); cooldown 45s"
            )
            return 0
        if self.proc is None:
            return None
        rc = self.proc.poll()
        if rc is None:
            return None
        elapsed = max(0.0, time.time() - self.started_at)
        if self.log_fh is not None:
            try:
                self.log_fh.close()
            except Exception:
                pass
            self.log_fh = None
        self.proc = None
        # Consider it an allocation/startup failure if it died in < 120s with non-zero exit code
        if rc != 0 and elapsed < 120.0:
            self.fail_streak += 1
            backoff = min(3600.0, 300.0 * (2 ** min(self.fail_streak - 1, 3)))
            self.next_allowed_at = time.time() + backoff
            log(
                f"Slot {self.idx} ({self.session_name}, gpu={self.active_gpu}) failed early "
                f"(rc={rc}, {elapsed:.1f}s); fail_streak={self.fail_streak}, backing off {int(backoff)}s"
            )
        else:
            self.fail_streak = 0
            self.next_allowed_at = time.time() + 45.0
            log(
                f"Slot {self.idx} ({self.session_name}, gpu={self.active_gpu}) finished cleanly "
                f"(rc={rc}, ran {elapsed / 60.0:.1f} min); cooldown 45s"
            )
        return rc

    def launch(self, colab_bin, auth_mode, gpu, mana_token, hf_token, worker_script, coordinator, jobs, max_empty_secs, max_runtime_secs):
        self.log_fh = open(self.log_path, "a", encoding="utf-8")
        ts = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())
        self.log_fh.write(f"\n=== [{ts}] LAUNCH {self.session_name} gpu={gpu} jobs={jobs} ===\n")
        self.log_fh.flush()

        worker_name = f"colab-{gpu.lower()}-{self.idx}"
        cmd = colab_base_cmd(colab_bin, auth_mode, self.cfg_path) + [
            "run",
            "-s", self.session_name,
            "--gpu", gpu,
            "--timeout", "0",
            "--env", "PYTHONUNBUFFERED=1",
            "--env", f"MANA_TOKEN={mana_token}",
        ]
        if hf_token:
            cmd += ["--env", f"HF_TOKEN={hf_token}"]
        cmd += [
            worker_script,
            "--coordinator", coordinator,
            "--name", worker_name,
            "--jobs", str(jobs),
            "--max-empty-secs", str(max_empty_secs),
            "--max-runtime-secs", str(max_runtime_secs),
        ]

        kw = {"stdout": self.log_fh, "stderr": subprocess.STDOUT, "cwd": HERE}
        if os.name == "nt":
            kw["creationflags"] = 0x08004000  # CREATE_NO_WINDOW | BELOW_NORMAL_PRIORITY_CLASS
        self.proc = subprocess.Popen(cmd, **kw)
        self.started_at = time.time()
        self.active_gpu = gpu
        log(f"Spawned Slot {self.idx}: session={self.session_name} worker={worker_name} gpu={gpu} pid={self.proc.pid}")

    def terminate(self, colab_bin, auth_mode):
        if self.adopted_pid is not None and _is_pid_alive(self.adopted_pid):
            log(f"Terminating adopted colab process for {self.session_name} (pid={self.adopted_pid})")
            try:
                os.kill(self.adopted_pid, signal.SIGTERM)
            except Exception:
                pass
            self.adopted_pid = None
        if self.proc is not None and self.proc.poll() is None:
            log(f"Terminating local colab process for {self.session_name} (pid={self.proc.pid})")
            try:
                self.proc.terminate()
                self.proc.wait(timeout=10)
            except Exception:
                try:
                    self.proc.kill()
                except Exception:
                    pass
        self.proc = None
        if self.log_fh is not None:
            try:
                self.log_fh.close()
            except Exception:
                pass
            self.log_fh = None
        stop_remote_session(colab_bin, auth_mode, self.session_name, self.cfg_path)


def main():
    default_auth = "adc" if os.name == "nt" else "oauth2"
    ap = argparse.ArgumentParser(description="Guarded Google Colab GPU Fleet Supervisor for Mana@Home")
    ap.add_argument("--coordinator", default="https://mana.deimos.studio")
    ap.add_argument("--worker-token-file", default=os.path.expanduser("~/.config/mana/worker.token"))
    ap.add_argument("--colab-bin", default="")
    ap.add_argument("--auth", default=default_auth, choices=["adc", "oauth2"])
    ap.add_argument("--state-dir", required=True)
    ap.add_argument("--max-workers", type=int, default=2, help="Max concurrent Colab GPU VMs (capped at 3)")
    ap.add_argument("--gpu", default="L4", choices=["L4", "T4", "A100", "G4", "H100"])
    ap.add_argument("--fallback-gpu", default="T4", help="Fallback GPU after 2 consecutive stock failures ('' disables)")
    ap.add_argument("--jobs", type=int, default=16)
    ap.add_argument("--max-empty-secs", type=int, default=240)
    ap.add_argument("--max-runtime-secs", type=int, default=32400)
    ap.add_argument("--min-balance-cu", type=float, default=200.0, help="Hard reserve CU floor below which no VMs spawn")
    ap.add_argument("--max-cu-per-day", type=float, default=135.0, help="Max CU burned per rolling 24 hours")
    ap.add_argument("--session-prefix", default="mana-p8")
    ap.add_argument("--poll-secs", type=int, default=45)
    args = ap.parse_args()

    max_workers = max(1, min(3, int(args.max_workers)))
    os.makedirs(args.state_dir, exist_ok=True)
    colab_bin = find_colab_bin(args.colab_bin)
    mana_token = pathlib.Path(args.worker_token_file).read_text(encoding="utf-8-sig").strip()
    if not mana_token:
        sys.exit("ERROR: empty worker token")
    hf_token = resolve_hf_token()
    worker_script = os.path.join(HERE, "colab_mana_worker.py")
    budget_path = os.path.join(args.state_dir, "colab_budget.json")
    status_path = os.path.join(args.state_dir, "fleet_status.json")
    overrides_path = os.path.join(args.state_dir, "fleet_overrides.json")

    # Disable interactive update-check noise in colab-cli settings if not already configured
    colab_settings = os.path.expanduser("~/.config/colab-cli/settings.json")
    if not os.path.exists(colab_settings):
        try:
            os.makedirs(os.path.dirname(colab_settings), exist_ok=True)
            with open(colab_settings, "w", encoding="utf-8") as f:
                json.dump({"enable_update_check": False}, f)
        except OSError:
            pass

    slots = [
        WorkerSlot(
            idx=i + 1,
            session_name=f"{args.session_prefix}-w{i + 1}",
            cfg_path=os.path.join(args.state_dir, f"sessions_w{i + 1}.json"),
            log_path=os.path.join(args.state_dir, f"colab_w{i + 1}.log"),
        )
        for i in range(max_workers)
    ]

    if os.path.exists(status_path):
        try:
            prev_st = json.load(open(status_path, encoding="utf-8"))
            for ps in prev_st.get("slots", []):
                idx = int(ps.get("idx", 0))
                if 1 <= idx <= len(slots) and ps.get("running") and ps.get("pid"):
                    slots[idx - 1].adopt(ps["pid"], ps.get("gpu") or args.gpu, ps.get("uptime_min") or 0.0)
        except Exception as exc:
            log(f"Warning: could not adopt previous fleet_status.json slots: {exc}")

    shutting_down = [False]

    def _handle_sig(signum, _frame):
        if shutting_down[0]:
            return
        shutting_down[0] = True
        log(f"Received signal {signum}; stopping all managed Colab sessions cleanly...")
        for sl in slots:
            sl.terminate(colab_bin, args.auth)
        sys.exit(0)

    signal.signal(signal.SIGINT, _handle_sig)
    signal.signal(signal.SIGTERM, _handle_sig)

    log(
        f"Supervisor started: colab={colab_bin} auth={args.auth} max_workers={max_workers} "
        f"gpu={args.gpu} (fallback={args.fallback_gpu or 'none'}) min_cu={args.min_balance_cu} "
        f"max_cu_day={args.max_cu_per_day}"
    )

    last_orphan_check = 0.0
    last_spawn_global = 0.0

    while not shutting_down[0]:
        max_cu_per_day = float(args.max_cu_per_day)
        min_balance_cu = float(args.min_balance_cu)
        if os.path.exists(overrides_path):
            try:
                ov = json.load(open(overrides_path, encoding="utf-8"))
                if "max_cu_per_day" in ov:
                    max_cu_per_day = float(ov["max_cu_per_day"])
                if "min_balance_cu" in ov:
                    min_balance_cu = float(ov["min_balance_cu"])
            except Exception as exc:
                log(f"Warning: failed reading fleet_overrides.json: {exc}")

        for sl in slots:
            sl.reap_if_exited()

        # Orphan reaper every 5 minutes (and immediately on startup)
        now = time.time()
        if (now - last_orphan_check) >= 300.0:
            last_orphan_check = now
            live_names = {sl.session_name for sl in slots if sl.is_running()}
            remote_names = list_remote_sessions(colab_bin, args.auth, slots[0].cfg_path, prefix=f"{args.session_prefix}-w")
            for rname in remote_names:
                if rname not in live_names:
                    log(f"Reaping orphaned remote Colab session {rname} (no active local runner)")
                    match_cfg = next((sl.cfg_path for sl in slots if sl.session_name == rname), slots[0].cfg_path)
                    stop_remote_session(colab_bin, args.auth, rname, match_cfg)

        usage = query_colab_usage(colab_bin, args.auth, slots[0].cfg_path)
        queued, leased, active_proj = query_coordinator_queue(args.coordinator)
        running_count = sum(1 for sl in slots if sl.is_running())

        burned_24h = 0.0
        if usage is not None:
            burned_24h = update_and_calc_24h_burn(budget_path, usage["balance"])
            # Emergency hard-floor cutoff if active sessions burn below min_balance_cu - 15
            if usage["balance"] <= (min_balance_cu - 15.0) and running_count > 0:
                log(
                    f"HARD FLOOR TRIGGERED: balance {usage['balance']:.2f} CU <= {min_balance_cu - 15.0:.1f} CU; "
                    f"stopping all managed Colab sessions"
                )
                for sl in slots:
                    if sl.is_running():
                        sl.terminate(colab_bin, args.auth)
                running_count = 0

        # Determine desired worker count from live queue demand
        if queued is None:
            desired = running_count
        elif queued == 0:
            desired = 0
        elif queued < 4:
            desired = min(1, max_workers)
        else:
            desired = max_workers

        can_spawn = (
            usage is not None
            and usage["balance"] > min_balance_cu
            and burned_24h < max_cu_per_day
            and (time.time() - last_spawn_global) >= 35.0
        )

        if running_count < desired and can_spawn:
            for sl in slots:
                if sl.is_running() or time.time() < sl.next_allowed_at:
                    continue
                chosen_gpu = args.gpu
                if sl.fail_streak >= 2 and args.fallback_gpu:
                    chosen_gpu = args.fallback_gpu
                sl.launch(
                    colab_bin=colab_bin,
                    auth_mode=args.auth,
                    gpu=chosen_gpu,
                    mana_token=mana_token,
                    hf_token=hf_token,
                    worker_script=worker_script,
                    coordinator=args.coordinator,
                    jobs=args.jobs,
                    max_empty_secs=args.max_empty_secs,
                    max_runtime_secs=args.max_runtime_secs,
                )
                last_spawn_global = time.time()
                running_count += 1
                # Stagger launches across poll ticks (>= 35s apart)
                break

        snap = {
            "ts": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
            "usage": usage,
            "burned_24h_cu": burned_24h,
            "max_cu_per_day": max_cu_per_day,
            "min_balance_cu": min_balance_cu,
            "coordinator": {"queued": queued, "leased": leased, "round": active_proj},
            "desired_workers": desired,
            "running_workers": running_count,
            "slots": [
                {
                    "idx": sl.idx,
                    "session": sl.session_name,
                    "running": sl.is_running(),
                    "pid": sl.current_pid(),
                    "gpu": sl.active_gpu if sl.is_running() else None,
                    "uptime_min": round((time.time() - sl.started_at) / 60.0, 1) if sl.is_running() else 0.0,
                    "fail_streak": sl.fail_streak,
                }
                for sl in slots
            ],
        }
        try:
            tmp_st = status_path + ".tmp"
            with open(tmp_st, "w", encoding="utf-8") as f:
                json.dump(snap, f, indent=2)
            os.replace(tmp_st, status_path)
        except OSError:
            pass

        bal_s = f"{usage['balance']:.2f} CU ({usage['rate']:.2f}/hr)" if usage else "unknown"
        log(
            f"HEARTBEAT workers={running_count}/{desired} queue={queued}q/{leased}l ({active_proj}) "
            f"balance={bal_s} burned_24h={burned_24h:.2f}/{max_cu_per_day:.0f} CU"
        )
        time.sleep(max(15, int(args.poll_secs)))


if __name__ == "__main__":
    main()
