"""Isolated r65 comparison: fixed holdout, ordinary GPU matches, no promotion permissions."""

import argparse
import json
from pathlib import Path
import time

import numpy as np
import torch

import mana_phase8_campaign as campaign
import model
import phase8_eval as evaluation
import swarm
import train


def holdout(state, root, arms):
    """Evaluate fully folded bundles on the same pair-based split as the final raw and EMA reports."""
    cardtext = str(state / "bootstrap/cardtext/cardtext_v3_32k.npy")
    dirs = [str(state / f"data/r{i:03}") for i in range(54, 66)]
    data = train.Data(dirs, load_critic=False, td_lambda=0.68, target_buckets=32768, cardtext_path=cardtext)
    device = train.device()
    torch.set_num_threads(2)
    if device.type == "cuda":
        torch.cuda.set_per_process_memory_fraction(0.30)
    data.place(device, 0)
    idx = np.flatnonzero((data.game // 2) % 10 == 0)

    def measure(bundle):
        return train.evaluate(
            model.load_bundle(str(bundle), device), None, data, idx, device, bs=512, pol_min_run=8
        )

    out = {"held_out": len(idx), "g61": measure(state / "checkpoints/r61_soup/bundle.pmnet")}
    for arm in arms:
        ck = root / arm / "checkpoints"
        report = json.loads((ck / "r65/report.json").read_text())
        if report["held_out"] != len(idx):
            raise ValueError("Holdout mismatch")
        out[arm] = {
            "raw": report["epochs"][-1],
            "ema": report["ema_eval"],
            "export": measure(ck / "r65/bundle.pmnet"),
            "soup": measure(ck / "r65_soup/bundle.pmnet"),
        }
    campaign.save_state(root / "holdout.json", out)
    print(json.dumps(out, indent=2), flush=True)


def suites(repo):
    keys = {}
    for suite in ("constructed-train-1200", "constructed-2", "constructed-ood-1"):
        entries = json.loads((repo / "archbench" / suite / "suite.json").read_text())["decks"]
        keys[suite] = {d["fnv64"] for d in entries}
    if keys["constructed-ood-1"] & (keys["constructed-train-1200"] | keys["constructed-2"]):
        raise ValueError("Out-of-distribution deck overlap")
    return ("constructed-2", "constructed-ood-1")


def submit(client, state, root, repo):
    """Same deals in each matchup. Use regular rounds, below live gates and above self-play."""
    bundles = {"g61": state / "checkpoints/r61_soup/bundle.pmnet"}
    for name in ("control", "balanced"):
        bundles[name] = root / name / "checkpoints/r65_soup/bundle.pmnet"
    hashes = {name: swarm.sha256_file(bundle) for name, bundle in bundles.items()}
    for g in range(62, 66):
        rows = []
        for arm in ("balanced", "control"):
            d = root / arm / f"checkpoints/r{g}"
            meta = json.loads((d / "experiment.json").read_text())
            rows.append((meta["seed"], meta["windows"]))
            if g == 62 and meta["parent"] != hashes["g61"]:
                raise ValueError("Different starting weights")
            if arm == "balanced":
                audit = json.loads((d / "report.json").read_text())["replay"][0]
                if (
                    audit["unique"] < 0.95 * (audit["selected"] - audit["held_out"])
                    or len({s["round"] for s in audit["groups"] if s["unique"]}) < 12
                    or any(s["unique"] != s["eligible"] for s in audit["groups"] if s["round"] == f"r{g:03}")
                ):
                    raise ValueError(f"Coverage target missed in r{g}")
        if rows[0] != rows[1]:
            raise ValueError(f"Different seeds or input shards in r{g}")

    path = root / "screen.json"
    plan = campaign.load_state(path) or dict(hashes=hashes, rounds={})
    if plan["hashes"] != hashes:
        raise ValueError("Screen already bound to other checkpoints")
    nets = {}
    for suite, games, seed in zip(suites(repo), (400, 120), (82_000_000, 83_000_000)):
        for a, b in (("balanced", "control"), ("balanced", "g61"), ("control", "g61")):
            name = f"{suite}-{a}-{b}"
            if name in plan["rounds"]:
                continue
            units = evaluation.match_units(
                client,
                "phase8-screen",
                name,
                65,
                str(bundles[a]),
                str(bundles[b]),
                str(repo / "archbench" / suite),
                games,
                seed,
                10,
                campaign.search_gpu_common(),
                256,
                nets=nets,
            )
            rid = evaluation.publish_once(client, units, 30)
            # Keep only the public identity of the assignments, never remote download links.
            expected = [{k: u[k] for k in ("id", "seed", "games", "learner", "opponents", "pins")} for u in units]
            plan["rounds"][name] = dict(id=rid, games=games, units=expected)
            campaign.save_state(path, plan)
    return plan


def collect(client, root, plan):
    report, scores = {}, {}
    cache = campaign.load_state(root / "accepted.json") or {}
    for name, assignment in plan["rounds"].items():
        rid = assignment["id"]
        if name in cache and cache[name]["status"]["id"] == rid:
            report[name] = cache[name]["status"]
            scores[name] = {int(k): v for k, v in cache[name]["pairs"].items()}
            continue
        status = client.call("GET", f"/rounds/{rid}")
        report[name] = dict(id=rid, units=status["units"], games=status["games"])
        if status["units"].get("accepted") != len(assignment["units"]):
            if (
                not any(status["units"].get(k, 0) for k in ("queued", "leased", "complete"))
                and not status["verify_pending"]
            ):
                report[name]["error"] = "Incomplete round"
            continue
        scores[name] = evaluation.results(client, rid, assignment["games"], assignment["units"], report[name])
        report[name]["score"] = evaluation.interval(scores[name].values())
        cache[name] = dict(status=report[name], pairs=scores[name])
        campaign.save_state(root / "accepted.json", cache)
    for suite in ("constructed-2", "constructed-ood-1"):
        a, b = (scores.get(f"{suite}-{arm}-g61") for arm in ("balanced", "control"))
        if a and b:
            if a.keys() != b.keys():
                raise ValueError("Screen deals differ")
            report[suite + "-delta"] = evaluation.interval(a[k] - b[k] for k in a)
    if len(scores) >= 6:
        report["decision"] = screen_decision(report)
    campaign.save_state(root / "scores.json", report)
    print(json.dumps(report), flush=True)
    return len(scores) == len(plan["rounds"]) or any("error" in v for v in report.values() if isinstance(v, dict))


def screen_decision(report):
    """Predeclared screen. Only a fresh, independent confirmation may support a recommendation."""
    if (
        report["constructed-2-balanced-control"]["score"]["mean"] < 0.515
        or report["constructed-2-balanced-g61"]["score"]["mean"] < 0.515
        or report["constructed-2-delta"]["mean"] <= 0
        or report["constructed-ood-1-balanced-control"]["score"]["mean"] < 0.50
        or report["constructed-ood-1-balanced-g61"]["score"]["mean"] < 0.50
    ):
        return "retain-champion"
    confirmation = report.get("confirm-balanced-g61", {}).get("score")
    if not confirmation:
        return "confirm"
    return "review" if confirmation["lower"] > 0.50 else "retain-champion"


def extend_once(client, state, root, repo, plan):
    if "confirm-balanced-g61" in plan["rounds"] or len(plan["rounds"]) != 6:
        return False
    if campaign.load_state(root / "scores.json").get("decision") != "confirm":
        return False
    a = root / "balanced/checkpoints/r65_soup/bundle.pmnet"
    b = state / "checkpoints/r61_soup/bundle.pmnet"
    if any(swarm.sha256_file(f) != plan["hashes"][k] for f, k in ((a, "balanced"), (b, "g61"))):
        raise ValueError("Network changed after screening")
    units = evaluation.match_units(
        client,
        "phase8-screen",
        "confirm-balanced-g61",
        65,
        str(a),
        str(b),
        str(repo / "archbench/constructed-2"),
        800,
        84_000_000,
        10,
        campaign.search_gpu_common(),
        256,
    )
    # At equal priority the coordinator takes the older round first. A fresh stream of
    # self-play cannot starve confirmation, and already queued self-play retains its turn.
    rid = evaluation.publish_once(client, units, 25)
    expected = [{k: u[k] for k in ("id", "seed", "games", "learner", "opponents", "pins")} for u in units]
    plan["rounds"]["confirm-balanced-g61"] = dict(id=rid, games=800, units=expected)
    campaign.save_state(root / "screen.json", plan)
    return True


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--state", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--repo", type=Path, default=Path(campaign.REPO))
    parser.add_argument("--token-file", type=Path, default=Path.home() / ".config/mana/trainer.token")
    parser.add_argument("--coordinator", default="https://mana.deimos.studio")
    parser.add_argument("action", choices=("holdout", "publish", "status", "watch", "run"))
    opts = parser.parse_args()
    if opts.action == "holdout":
        holdout(opts.state.resolve(), opts.out.resolve(), ["control", "balanced"])
    else:
        api = swarm.Client(opts.coordinator, opts.token_file.read_text().strip())
        if opts.action == "publish":
            submit(api, opts.state.resolve(), opts.out.resolve(), opts.repo.resolve())
        else:
            screen = campaign.load_state(opts.out / "screen.json")
            if opts.action == "watch" and not screen:
                raise ValueError("Publish a screen before watching it")
            while True:
                try:
                    if opts.action == "run" and (not screen or len(screen["rounds"]) < 6):
                        gate = api.call("GET", "/gates/77")
                        if gate["round"] != 65 or gate["run"] != "txv3":
                            raise ValueError("Unexpected live gate identity")
                        if gate["status"] in ("running", "held") or gate["held"]:
                            print("Waiting for gate 77 before publishing the r65 comparison", flush=True)
                            time.sleep(60)
                            continue
                        screen = submit(api, opts.state.resolve(), opts.out.resolve(), opts.repo.resolve())
                    done = collect(api, opts.out, screen)
                    if opts.action == "status":
                        break
                    if done and not extend_once(
                        api, opts.state.resolve(), opts.out.resolve(), opts.repo.resolve(), screen
                    ):
                        break
                except (OSError, RuntimeError) as exc:
                    if opts.action == "status":
                        raise
                    print(f"Retrying screen after {type(exc).__name__}", flush=True)
                time.sleep(300)
