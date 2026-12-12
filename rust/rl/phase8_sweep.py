"""Resume the frozen comparison, then run single-variable r65 replays in isolation."""
import argparse
from pathlib import Path
import subprocess
import sys
import time

import mana_phase8_campaign as campaign
from phase8_compare import VARIANTS, replay
from phase8_screen import holdout

ARMS = [key for key in VARIANTS if key not in ("control", "balanced")]


def ready(scores):
    names = [f"{suite}-{pair}" for suite in ("constructed-2", "constructed-ood-1")
             for pair in ("balanced-control", "balanced-g61", "control-g61")]
    if scores.get("decision") not in ("review", "retain-champion"):
        return False
    if scores["decision"] == "review" or "confirm-balanced-g61" in scores:
        names.append("confirm-balanced-g61")
    return all("score" in scores.get(name, {}) and "error" not in scores[name] for name in names)


def available(state):
    if (campaign.load_state(state / "state.json") or {}).get("phase") not in ("wait_selfplay", "wait_eval"):
        return False
    try:
        metrics = subprocess.check_output(
            ["nvidia-smi", "-i", "0", "--query-gpu=temperature.gpu,memory.free,utilization.gpu",
             "--format=csv,noheader,nounits"], text=True, timeout=10)
        temp, free, load = map(float, metrics.split(","))
        return temp < 76 and free >= 8192 and load < 80
    except (ValueError, OSError, subprocess.SubprocessError):
        return False


def run(state, screen):
    root = screen / "sweep"
    root.mkdir(exist_ok=True)
    def status(phase, arm=None):
        campaign.save_state(root / "status.json", dict(phase=phase, arm=arm, updated=int(time.time())))
    if (root / "holdout.json").exists():
        if not all(name in campaign.load_state(root / "holdout.json") for name in ARMS):
            raise ValueError("Incomplete sweep report")
        status("complete")
        return
    status("screen")
    if not ready(campaign.load_state(screen / "scores.json") or {}):
        subprocess.run([sys.executable, "-u", str(Path(__file__).with_name("phase8_screen.py")),
                        "--state", str(state), "--out", str(screen), "run"], check=True)
    if not ready(campaign.load_state(screen / "scores.json") or {}):
        status("blocked")
        raise ValueError("Comparison incomplete. Check scores.json before retrying.")

    def wait(arm):
        status("waiting", arm)
        while not available(state):
            time.sleep(60)
        status("running", arm)

    for name in ARMS:
        replay(state, root, name, before_train=lambda: wait(name), reference=screen / "balanced")
    wait("holdout")
    holdout(state, root, ARMS)
    status("complete")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--state", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    run(args.state.resolve(), args.out.resolve())
