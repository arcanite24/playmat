"""Phase 7 Deep-Search GPU PFSP Self-Play Runner on Colab A100/L4 (`Obs-v5` + `32k` `TxV2` + `constructed-train-800`).

Features:
- Downloads Linux `selfplay` binary, `Mage.Server/career-src` (including `train-800`), `archbench/<suite>`,
  `code/rl/*`, `cardtext/*` (`cardtext_v2_32k.npy`, `cardtext_v2_4k.npy`, `card_registry_32k.txt`), and all
  referenced PFSP checkpoints from Hugging Face.
- Launches ONE single-process multi-model `unix://` `infer_server.py` (`--amp 1 --max-batch 512 --wait-ms 0.5`),
  seamlessly serving `Obs-v5` `TxV2` (`32k`), `Obs-v4` `TxV2`, and Phase 6 `Tx` (`4k`) models simultaneously.
- Runs `selfplay` with Wave 1/2/3 search enhancements (`+prog_worlds=1`, `+threat_w=500`, `+playout=2`,
  `+forced_k=200`, `+solver=1`, `+fpu_vnode=1`, `+belief_ms=1`, `+temp=1000+temp_turn=12`, optional `+act_q_fpu=1`).
- Compacts shards with `data.compact_dir` and uploads `data/<round>/merged.*` to `nerijs/playmat-ai-selfplay`.
"""

import argparse
import json
import os
import re
import socket
import subprocess
import sys
import threading
import time


def wait_unix(sock_path: str, timeout: float = 180.0) -> bool:
    t0 = time.time()
    while time.time() - t0 < timeout:
        if os.path.exists(sock_path):
            try:
                s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
                s.settimeout(1.0)
                s.connect(sock_path)
                s.close()
                return True
            except OSError:
                pass
        time.sleep(0.25)
    return False


def extract_ckpt_tokens(opponents_spec: str):
    """Finds `ckpt:<name>` placeholders inside a custom `--opponents` string."""
    if not opponents_spec:
        return []
    return re.findall(r"ckpt:([A-Za-z0-9._-]+)", opponents_spec)


def build_ismcts_cfg(
    sock_path: str,
    iters: int,
    samples: int,
    cpuct: int,
    vloss: int,
    threat_w: int,
    playout: int,
    prog_worlds: int,
    forced_k: int,
    act_q_fpu: int,
    temp: int,
    temp_turn: int,
) -> str:
    flags = [
        f"net=unix://{sock_path}",
        "hide=1",
        f"iters={iters}",
        f"samples={samples}",
        f"cpuct={cpuct}",
        "leaf_blend=1000",
        "gumbel_root=1",
        "multi_tree=1",
        "mulligan_net=1",
        "width=24",
        "consider=16",
        "extra_turns=2",
        "belief_ms=1",
        "fpu_vnode=1",
        "solver=1",
        f"vloss={vloss}",
    ]
    if threat_w > 0:
        flags.append(f"threat_w={threat_w}")
    if playout > 0:
        flags.append(f"playout={playout}")
    if prog_worlds > 0:
        flags.append(f"prog_worlds={prog_worlds}")
    if forced_k > 0:
        flags.append(f"forced_k={forced_k}")
    if act_q_fpu > 0:
        flags.append(f"act_q_fpu={act_q_fpu}")
    flags.append(f"temp={temp}")
    flags.append(f"temp_turn={temp_turn}")
    return "cfg:policy=ismcts+" + "+".join(flags)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--round", required=True, help="dataset round folder name (e.g. p7-r27-t800)")
    ap.add_argument(
        "--suite",
        default="constructed-train-800",
        choices=["constructed-train-800", "constructed-train-450", "constructed-train-200", "constructed-2", "hardening-v2"],
    )
    ap.add_argument("--learner-ckpt", default="p7-w2-txv2-51m-32k")
    ap.add_argument("--sib-ckpt", default="p7-w2-txv2-28m-32k", help="sibling checkpoint in PFSP lineup ('' disables)")
    ap.add_argument("--ood-ckpt", default="p6pre-5m-carddrop", help="anchor/prior checkpoint in PFSP lineup ('' disables)")
    ap.add_argument(
        "--opponents",
        default="",
        help="optional explicit PFSP lineup override (supports `self*4;ckpt:<name>*3;host@s6*1`)",
    )
    ap.add_argument("--games", type=int, default=1200)
    ap.add_argument("--iters", type=int, default=512)
    ap.add_argument("--opp-iters", type=int, default=0, help="opponent MCTS iters (0 -> max(256, iters // 2))")
    ap.add_argument("--samples", type=int, default=8)
    ap.add_argument("--cpuct", type=int, default=1000)
    ap.add_argument("--vloss", type=int, default=16)
    ap.add_argument("--jobs", type=int, default=24)
    ap.add_argument("--keep", type=int, default=400)
    ap.add_argument("--fast-iters", type=int, default=64)
    ap.add_argument("--threat-w", type=int, default=500)
    ap.add_argument("--playout", type=int, default=2)
    ap.add_argument("--prog-worlds", type=int, default=1)
    ap.add_argument("--forced-k", type=int, default=200)
    ap.add_argument("--act-q-fpu", type=int, default=0, help="enable +act_q_fpu=1 on learner (0 or 1)")
    ap.add_argument("--opp-act-q-fpu", type=int, default=0, help="enable +act_q_fpu=1 on neural opponents (0 or 1)")
    ap.add_argument("--temp", type=int, default=1000)
    ap.add_argument("--opp-temp", type=int, default=750)
    ap.add_argument("--temp-turn", "--temp-turns", dest="temp_turn", type=int, default=12)
    ap.add_argument("--max-batch", type=int, default=512)
    ap.add_argument("--wait-ms", type=float, default=0.5)
    ap.add_argument("--compile-server", action="store_true", help="enable static-bucketed torch.compile in infer_server.py")
    ap.add_argument("--seed", type=int, default=27000)
    ap.add_argument("--tag", type=int, default=27)
    ap.add_argument("--timeout-secs", type=int, default=360)
    ap.add_argument("--watchdog-secs", type=int, default=10800)
    ap.add_argument("--hardening-v2", action="store_true")
    ap.add_argument("--models-repo", default="nerijs/playmat-ai-checkpoints")
    ap.add_argument("--dataset-repo", default="nerijs/playmat-ai-selfplay")
    ap.add_argument("--work-dir", default="/content/playmat_p7sp")
    ap.add_argument("--no-upload", action="store_true")
    args = ap.parse_args()

    t0 = time.time()
    subprocess.run([sys.executable, "-m", "pip", "install", "-q", "huggingface_hub", "hf_xet"], check=True)
    import torch
    from huggingface_hub import HfApi, snapshot_download

    tok = os.environ.get("HF_TOKEN")
    if not tok and not args.no_upload:
        sys.exit("PHASE7_SP error: HF_TOKEN env var not set")

    use_hardening = bool(args.hardening_v2 or args.suite == "hardening-v2")
    dl_suite = "constructed-2" if args.suite == "hardening-v2" else args.suite

    dev_name = torch.cuda.get_device_name(0) if torch.cuda.is_available() else "CPU"
    print(
        f"PHASE7_SP round={args.round} suite={args.suite} learner={args.learner_ckpt} "
        f"iters={args.iters} act_q_fpu={args.act_q_fpu} prog_worlds={args.prog_worlds} "
        f"threat_w={args.threat_w} playout={args.playout} temp_turn={args.temp_turn} "
        f"device={dev_name} cpus={os.cpu_count()} games={args.games}",
        flush=True,
    )

    work = os.path.abspath(args.work_dir)
    os.makedirs(os.path.join(work, "rust", "crates", "playmat-ai"), exist_ok=True)
    for base_dir, link_path in [
        ("/home/playmat", "/home/playmat/mage"),
        ("/home/brandonalamgarcianeri", "/home/brandonalamgarcianeri/playmat"),
    ]:
        try:
            os.makedirs(base_dir, exist_ok=True)
            if os.path.islink(link_path) or os.path.exists(link_path):
                try:
                    os.unlink(link_path)
                except OSError:
                    pass
            if not os.path.exists(link_path):
                os.symlink(work, link_path)
        except OSError:
            pass

    raw_ckpts = [args.learner_ckpt]
    if args.opponents:
        raw_ckpts += extract_ckpt_tokens(args.opponents)
    else:
        if args.sib_ckpt:
            raw_ckpts.append(args.sib_ckpt)
        if args.ood_ckpt:
            raw_ckpts.append(args.ood_ckpt)
    ckpts = [c for c in dict.fromkeys(raw_ckpts) if c]

    patterns = [
        "bin/linux-x86_64/selfplay",
        f"archbench/{dl_suite}/*",
        "archbench/constructed-2/*",
        "Mage.Server/career-src/*",
        "Mage.Server/career-src/**",
        "code/rl/infer_server.py",
        "code/rl/model.py",
        "code/rl/cardtext.py",
        "code/rl/train.py",
        "code/rl/data.py",
        "cardtext/*",
    ] + [f"checkpoints/{c}/*" for c in ckpts]

    ignore_patterns = []
    for tdir in ("train-200", "train-450", "train-800"):
        if tdir not in dl_suite:
            ignore_patterns.append(f"Mage.Server/career-src/{tdir}/*")

    snapshot_download(
        repo_id=args.models_repo,
        repo_type="model",
        local_dir=work,
        allow_patterns=patterns,
        ignore_patterns=ignore_patterns or None,
        token=tok,
    )
    rl_dir = os.path.join(work, "code", "rl")
    os.makedirs(os.path.join(rl_dir, "data"), exist_ok=True)
    for fn in ("cardtext.npy", "cardtext_sem.npy", "cardtext_v2_4k.npy", "cardtext_v2_32k.npy", "card_registry_32k.txt"):
        src = os.path.join(work, "cardtext", fn)
        dst = os.path.join(rl_dir, "data", fn)
        if os.path.exists(src) and not os.path.exists(dst):
            os.symlink(src, dst)

    sp_bin = os.path.join(work, "bin", "linux-x86_64", "selfplay")
    os.chmod(sp_bin, 0o755)
    out_dir = os.path.join(work, "shards", args.round)
    os.makedirs(out_dir, exist_ok=True)

    # Single multi-model unix:// infer_server.py sharing one CUDA context across all PFSP checkpoints
    pid = os.getpid()
    socks = {}
    model_specs = []
    for idx, c in enumerate(ckpts):
        sp = f"/tmp/p7sp_{pid}_{idx}.sock"
        if os.path.exists(sp):
            try:
                os.unlink(sp)
            except OSError:
                pass
        socks[c] = sp
        model_specs.append(f"unix://{sp}={os.path.join(work, 'checkpoints', c)}")

    srv_log = os.path.join(work, "infer_server.log")
    srv_lf = open(srv_log, "w")
    srv_cmd = [
        sys.executable,
        "-u",
        os.path.join(rl_dir, "infer_server.py"),
        "--models",
        ",".join(model_specs),
        "--port",
        "-1",
        "--amp",
        "1",
        "--max-batch",
        str(args.max_batch),
        "--wait-ms",
        str(args.wait_ms),
    ]
    if args.compile_server:
        srv_cmd.append("--compile")

    srv_proc = subprocess.Popen(srv_cmd, cwd=rl_dir, stdout=srv_lf, stderr=subprocess.STDOUT)

    try:
        for c, sp in socks.items():
            if not wait_unix(sp, timeout=180.0):
                srv_lf.flush()
                tail = "\n".join(open(srv_log).read().splitlines()[-30:]) if os.path.exists(srv_log) else ""
                raise RuntimeError(f"infer_server unix socket failed for {c} ({sp}):\n{tail}")
        print(f"MULTI-MODEL UNIX INFER SERVER READY ({len(socks)} models: {list(socks.keys())})", flush=True)

        opp_iters = args.opp_iters if args.opp_iters > 0 else max(256, args.iters // 2)
        learner = build_ismcts_cfg(
            sock_path=socks[args.learner_ckpt],
            iters=args.iters,
            samples=args.samples,
            cpuct=args.cpuct,
            vloss=args.vloss,
            threat_w=args.threat_w,
            playout=args.playout,
            prog_worlds=args.prog_worlds,
            forced_k=args.forced_k,
            act_q_fpu=args.act_q_fpu,
            temp=args.temp,
            temp_turn=args.temp_turn,
        )

        def opp_cfg_for(ckpt_name: str) -> str:
            return build_ismcts_cfg(
                sock_path=socks[ckpt_name],
                iters=opp_iters,
                samples=args.samples,
                cpuct=args.cpuct,
                vloss=args.vloss,
                threat_w=args.threat_w,
                playout=args.playout,
                prog_worlds=args.prog_worlds,
                forced_k=0,
                act_q_fpu=args.opp_act_q_fpu,
                temp=args.opp_temp,
                temp_turn=args.temp_turn,
            )

        suite_path = os.path.join(work, "archbench", dl_suite)
        if use_hardening:
            c2 = json.loads(open(os.path.join(work, "archbench", "constructed-2", "suite.json")).read())
            kws = (
                "control", "spirits", "dimir-midrange",
                "stompy", "landfall", "vigorbloom", "angels", "dragons", "greasefang",
                "humans", "company", "weenie", "sacrifice", "vampires", "lizards",
            )
            hdecks = [d for d in c2["decks"] if any(k in d["file"] for k in kws)]
            hdir = os.path.join(work, "archbench", "hardening-v2")
            os.makedirs(hdir, exist_ok=True)
            with open(os.path.join(hdir, "suite.json"), "w") as f:
                json.dump(
                    dict(c2, suite="hardening@2", decks=hdecks, deals=len(hdecks) * (len(hdecks) - 1), mulligans=True),
                    f,
                    indent=2,
                )
            suite_path = hdir
            print(f"HARDENING-V2 SUITE READY: {len(hdecks)} BigMana+GoWide+Control decks", flush=True)

        if args.opponents:
            opponents = re.sub(
                r"ckpt:([A-Za-z0-9._-]+)",
                lambda m: opp_cfg_for(m.group(1)),
                args.opponents,
            )
        else:
            parts_opp = ["self*4"]
            if args.sib_ckpt:
                parts_opp.append(f"{opp_cfg_for(args.sib_ckpt)}*3")
            if args.ood_ckpt:
                w_ood = 1 if use_hardening else 2
                parts_opp.append(f"{opp_cfg_for(args.ood_ckpt)}*{w_ood}")
            w_host = 2 if use_hardening else 1
            parts_opp.append(f"host@s6*{w_host}")
            opponents = ";".join(parts_opp)

        cmd = [
            sp_bin,
            "--out", out_dir,
            "--repo", work,
            "--suite", suite_path,
            "--learner", learner,
            "--opponents", opponents,
            "--games", str(args.games),
            "--jobs", str(args.jobs),
            "--keep", str(args.keep),
            "--fast", f"ismcts:{args.fast_iters}",
            "--seed", str(args.seed),
            "--tag", str(args.tag),
        ]
        env = dict(
            os.environ,
            PLAYMAT_REPO=work,
            RAYON_NUM_THREADS=str(args.jobs),
            PLAYMAT_GAME_TIMEOUT_SECS=str(args.timeout_secs),
        )
        print("RUN $", " ".join(cmd[:10]), "...", flush=True)
        pr = subprocess.Popen(cmd, cwd=work, env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, bufsize=1)
        wd = threading.Timer(float(args.watchdog_secs), pr.kill)
        wd.daemon = True
        wd.start()
        try:
            for line in pr.stdout:
                print(line, end="", flush=True)
            pr.wait()
        finally:
            wd.cancel()
        if pr.returncode != 0:
            sys.exit(f"selfplay failed with rc={pr.returncode}")
    finally:
        srv_proc.terminate()
        try:
            srv_proc.wait(timeout=5)
        except Exception:
            srv_proc.kill()
        srv_lf.close()
        for sp in socks.values():
            if os.path.exists(sp):
                try:
                    os.unlink(sp)
                except OSError:
                    pass
        try:
            lines = open(srv_log).read().strip().splitlines()
            print("INFER_SRV TAIL:\n  " + "\n  ".join(lines[-8:]), flush=True)
        except Exception:
            pass

    print(f"COMPACTING {out_dir}...", flush=True)
    sys.path.insert(0, rl_dir)
    from data import compact_dir  # noqa: E402

    compact_dir(out_dir, min_shards=0)
    if not args.no_upload:
        api = HfApi(token=tok)
        print(f"UPLOADING {out_dir}/merged.* -> {args.dataset_repo}/data/{args.round}", flush=True)
        api.upload_folder(
            folder_path=out_dir,
            path_in_repo=f"data/{args.round}",
            repo_id=args.dataset_repo,
            repo_type="dataset",
            allow_patterns=["merged.*"],
            commit_message=f"Phase 7 Obs-v5 32k PFSP shards on {args.suite}: {args.round}",
        )
    print(f"PHASE7_SP ALL DONE ({args.round}) in {time.time() - t0:.1f} s", flush=True)


if __name__ == "__main__":
    main()
