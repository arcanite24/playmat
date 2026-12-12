"""Reproduce Phase 8 training from archived rounds with isolated checkpoints and paired seeds."""

import argparse
import json
from pathlib import Path

import mana_phase8_campaign as campaign
import swarm


# Run these in separate directories after the control screen. Change a single factor per arm.
VARIANTS = {
    "control": {},
    "balanced": {},
    "recent-3": {"policy_recent": 3},
    "recent-5": {"policy_recent": 5},
    "lr-half": {"lr": 2e-5},
    "muon-half": {"muon_lr": 5e-4},
    "ema-995": {"ema": 0.995},
    "no-parent-blend": {"ckpt_ema": 0.0},
}


def replay(state, root, arm, *, before_train=None, reference=None):
    output = root / arm
    # Both arms use the same low-priority schedule even if the wall clock changes.
    args = campaign.parse_args(["--work-dir", str(output)])
    args.replay_mode = "control" if arm == "control" else "balanced"
    for name, value in VARIANTS[arm].items():
        setattr(args, name, value)
    args.low_power = True
    args.run = f"replay-{arm}"
    cardtext = str(state / "bootstrap/cardtext/cardtext_v3_32k.npy")
    parent = state / "checkpoints/r61_soup"
    for gen in range(62, 66):
        args.training_seed = 12600 + gen
        dirs = [str(state / f"data/r{i:03}") for i in range(gen - 11, gen + 1)]
        if not all((Path(d) / "merged.meta.i32").is_file() for d in dirs):
            raise ValueError("Experiment requires the original compacted r51 through r65 windows")
        out = output / f"checkpoints/r{gen}"
        out.mkdir(parents=True, exist_ok=True)
        marker = out / "experiment.json"
        config = dict(
            arm=arm,
            seed=args.training_seed,
            parent=swarm.sha256_file(parent / "bundle.pmnet"),
            windows=[swarm.sha256_file(Path(d) / "merged.meta.i32") for d in dirs],
        )
        if reference:
            original = json.loads((reference / f"checkpoints/r{gen}/experiment.json").read_text())
            if (any(original[k] != config[k] for k in ("seed", "windows"))
                    or (gen == 62 and original["parent"] != config["parent"])):
                raise ValueError(f"Inputs changed since balanced r{gen}")
        if VARIANTS[arm]:
            config["variant"] = VARIANTS[arm]
        if marker.exists():
            if json.loads(marker.read_text()) != config or not (out / "bundle.pmnet").exists():
                raise ValueError(f"Mismatch in {out}. Use a fresh experiment directory.")
        else:
            if before_train:
                before_train()
            campaign.train_phase8_candidate(args, str(parent), dirs, str(out), cardtext)
            campaign.save_state(marker, config)
        parent = out
    campaign.build_trajectory_soup(str(output), 65, str(parent), cardtext, args.arch, args.project, args.run)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--state", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--arm", choices=tuple(VARIANTS), required=True)
    options = parser.parse_args()
    replay(options.state.resolve(), options.out.resolve(), options.arm)
