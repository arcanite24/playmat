"""Emit only aggregate training telemetry. No coordinator credentials or raw logs are read out."""
import json
from pathlib import Path
import re
import subprocess
import time

ARMS = ("control", "balanced", "recent-3", "recent-5", "lr-half", "muon-half", "ema-995", "no-parent-blend")


def read(path):
    if path.is_file():
        return json.loads(path.read_text(encoding="utf-8-sig"))
    return {}


def allowed(value, choices):
    return value if value in choices else None


def metrics(row):
    return dict(policy=float(row["policy_ce"]), value=float(row["value_logloss"]),
                accuracy=float(row["accuracy_not_quick"]))


def coverage(report):
    if not report.get("replay"):
        return None
    run = report["replay"][-1]
    groups = run["groups"]
    return dict(unique=int(run["unique"]), selected=int(run["selected"]), held=int(run["held_out"]),
                eligible=sum(int(g["eligible"]) for g in groups),
                rounds=len({g["round"] for g in groups if g["unique"]}),
                learners=len({g["learner"] for g in groups if g["unique"] and g["learner"] != "unknown"}),
                focused=sum(int(g["unique"]) for g in groups if g["suite"] == "constructed-2"))


def worker(path):
    with path.open("rb") as stream:
        stream.seek(max(0, path.stat().st_size - 262144))
        lines = stream.read().replace(b"\0", b"").decode("utf8", "ignore").splitlines()
    jobs, rate, outcomes = None, None, []
    for line in lines:
        start = re.match(r"PLAY .*\((\d+) jobs\)", line)
        if start:
            jobs = int(start[1])
        run = re.match(r"RUN \S+ (\d+) games \(0 failed\) in ([\d.]+) s", line)
        if run and float(run[2]) > 0:
            rate = round(3600 * int(run[1]) / float(run[2]), 1)
        if line.startswith(("DONE ", "RELEASE ", "FAIL ")):
            outcomes.append(line.split()[0])
    tail = outcomes[-20:]
    return dict(jobs=jobs, rate=rate, outcomes=len(tail), releases=tail.count("RELEASE"), failures=tail.count("FAIL"))


def snapshot(root, log):
    state, screen = root / "state", root / "replay-r65"
    s = read(state / "state.json")
    gen = int(s["gen"])
    history = []
    for i in range(max(1, gen-11), gen+1):
        ck = state / f"checkpoints/r{i}"
        report = read(ck / "report.json")
        if not report.get("ema_eval"):
            continue
        parent = read(ck / "lineage.json").get("parent", "")
        recipe = read(ck.with_name(ck.name + "_soup") / "soup_meta.json").get("recipe", [])
        members = [[int(item["ckpt"][1:]), float(item["weight"])] for item in recipe
                   if re.fullmatch(r"r\d+", item["ckpt"])]
        history.append(dict(round=i, **metrics(report["ema_eval"]), coverage=coverage(report),
                            parent=parent if re.fullmatch(r"r\d+(_soup)?", parent) else None, members=members))
    base = read(screen / "holdout.json")
    sweep = read(screen / "sweep/holdout.json")
    comparisons = {name: metrics(data["soup"]) for name in ARMS if (data := (base | sweep).get(name))}
    if "g61" in base:
        comparisons = {"g61": metrics(base["g61"]), **comparisons}
    status = read(screen / "sweep/status.json")
    scores = read(screen / "scores.json")
    matches = []
    for name, row in scores.items():
        if re.fullmatch(r"(?:constructed-(?:2|ood-1)-(?:balanced-control|balanced-g61|control-g61)|confirm-balanced-g61)", name):
            score = row.get("score")
            matches.append(dict(name=name, games=int(row["games"]), score=float(score["mean"]) if score else None))
    stats = worker(log)
    try:
        measures = subprocess.check_output(
            ["nvidia-smi", "-i", "0", "--query-gpu=utilization.gpu,memory.used,memory.total,temperature.gpu",
             "--format=csv,noheader,nounits"], text=True, timeout=6)
        load, used, total, temp = map(float, measures.split(","))
        stats.update(load=load, used=used, total=total, temp=temp)
    except (ValueError, OSError, subprocess.SubprocessError):
        pass
    return dict(version=1, updated=int(time.time()), gen=gen, champion=int(s["best_gen"]),
                phase=allowed(s["phase"], ("publish_selfplay", "wait_selfplay", "train", "wait_eval", "publish_eval")),
                gate=int(s.get("active_gate_id") or 0), history=history, worker=stats,
                comparison=dict(models=comparisons, held=int(base.get("held_out", 0)), matches=matches,
                                decision=allowed(scores.get("decision"), ("confirm", "review", "retain-champion")),
                                phase=allowed(status.get("phase"), ("screen", "waiting", "running", "complete", "blocked")),
                                arm=allowed(status.get("arm"), (*ARMS, "holdout")),
                                coverage=coverage(read(screen / "balanced/checkpoints/r65/report.json"))))


if __name__ == "__main__":
    home = Path.home()
    print(json.dumps(snapshot(home / "mana-phase8", home / "AppData/Local/ManaAtHome/worker.log"), allow_nan=False))
