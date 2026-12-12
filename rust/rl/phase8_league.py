"""Allocate at most one historical opponent slot to a measured weakness."""
import collections
import json
import math
from pathlib import Path

import swarm
from phase8_league_report import network


def choose(root, gen, champion, sha):
    """Pool seat-pair means and variances over six generations, separately for each suite."""
    root = Path(root)
    arch = Path(champion).parent / "arch.json"
    if not arch.exists():
        return {}
    architecture = json.loads(arch.read_text())
    stats = collections.defaultdict(list)
    bundles = {}
    for old in range(max(1, gen - 6), gen):
        report = root / "data" / f"r{old:03}" / "league.json"
        if report.exists():
            for row in json.loads(report.read_text())["by_matchup"]:
                if row["learner"] == sha and row["opponent"] != sha and row["pairs"] >= 2:
                    stats[row["suite"], row["opponent"]].append(row)
        ck = root / "checkpoints" / f"r{old}"
        path = ck / "bundle.pmnet"
        if (path.is_file() and not (ck / "QUARANTINED").exists() and (ck / "arch.json").exists()
                and json.loads((ck / "arch.json").read_text()) == architecture):
            bundles[swarm.sha256_file(path)] = str(path)
    selected = {}
    for (suite, opponent), rows in sorted(stats.items()):
        n = sum(r["pairs"] for r in rows)
        if n < 32 or opponent not in bundles:
            continue
        mean = sum(r["mean"] * r["pairs"] for r in rows) / n
        ss = sum((r["pairs"] - 1) * r["pairs"] * ((r["upper"] - r["mean"]) / 1.96) ** 2
                 + r["pairs"] * (r["mean"] - mean) ** 2 for r in rows)
        upper = mean + 1.96 * math.sqrt(ss / (n * (n - 1)))
        adjusted = (n * mean + 10) / (n + 20)
        if upper < .5 and adjusted < selected.get(suite, {}).get("adjusted", .45):
            selected[suite] = dict(path=bundles[opponent], sha=opponent, pairs=n, mean=mean, adjusted=adjusted)
    return selected


def allocate(client, units, picks, champion_sha, nets, iters, search):
    # Only replace the one-weight historical opponent. Preserve exploration, suite and learner ratios.
    pools = {}
    for unit in units:
        suite = unit["pins"]["suite"]
        if suite not in picks or unit["kind"] != "selfplay-gpu" or network(unit["learner"]) != champion_sha:
            continue
        if suite not in pools:
            opponents = list(unit["opponents"])
            if (sum(o["weight"] for o in opponents) < 10 or len(opponents) < 4
                    or opponents[-2]["weight"] != 1 or "net=@" not in opponents[-2]["config"]
                    or any(network(o["config"]) == picks[suite]["sha"] for o in opponents)):
                continue
            cfg = swarm.swarm_spec(
                f'cfg:policy=ismcts+net={picks[suite]["path"]}+iters={iters}{search}+temp=750+temp_turn=12',
                client, nets)
            if network(cfg) != picks[suite]["sha"]:
                raise ValueError("Historical bundle changed before upload")
            opponents[-2] = dict(config=cfg, weight=1)
            refs = swarm.net_refs(client, unit["learner"], [o["config"] for o in opponents], nets)
            pools[suite] = opponents, refs
        unit["opponents"], unit["nets"] = pools[suite]
    return sorted(pools)
