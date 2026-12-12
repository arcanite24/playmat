"""Summarize opponent coverage and accepted GPU time from trusted coordinator results."""

import argparse
import collections
import json
from pathlib import Path

from phase8_eval import interval, paired_scores
import swarm


def network(spec):
    return spec.split("net=@")[-1].split("+")[0]


def summarize(rows):
    scores = collections.defaultdict(list)
    timing = collections.Counter()
    for row in rows:
        unit = row["work"]
        if unit["kind"] != "selfplay-gpu":
            continue
        suite = unit["pins"]["suite"]
        net = network(unit["learner"])
        manifest = row["manifest"]
        timing["games"] += len(manifest["games"])
        timing["accepted_worker_ms"] += manifest["elapsed_ms"]
        by_opponent = collections.defaultdict(list)
        for game in manifest["games"]:
            opponent = network(unit["opponents"][game["opponent"]]["config"])
            by_opponent[opponent].append(game)
        for opponent, games in by_opponent.items():
            if opponent == "self":
                timing["mirror_games"] += len(games)
                continue
            deals = {game["deal"] for game in games}
            complete = [game for game in games if game["deal"] ^ 1 in deals]
            timing["unpaired_games"] += len(games) - len(complete)
            scores[(net, suite, opponent)].extend(paired_scores([dict(games=complete)]).values())
    rates = []
    for (net, suite, opp), values in sorted(scores.items()):
        stats = interval(values) if len(values) > 1 else {"pairs": len(values)}
        rates.append(dict(learner=net, suite=suite, opponent=opp, **stats))
    seconds = timing["accepted_worker_ms"] / 1000
    return dict(
        counts=dict(timing),
        games_per_accepted_worker_hour=3600 * timing["games"] / seconds if seconds else None,
        by_matchup=rates,
    )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--token-file", type=Path, default=Path.home() / ".config/mana/trainer.token")
    parser.add_argument("--coordinator", default="https://mana.deimos.studio")
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("round_ids", nargs="+", type=int)
    opts = parser.parse_args()
    client = swarm.Client(opts.coordinator, opts.token_file.read_text().strip())
    reports, rows = {}, []
    for rid in dict.fromkeys(opts.round_ids):
        records = client.call("GET", f"/rounds/{rid}/results?state=accepted")
        reports[rid] = summarize(records)
        rows.extend(records)
    opts.out.write_text(json.dumps(dict(rounds=reports, pooled=summarize(rows)), indent=2), encoding="utf-8")
