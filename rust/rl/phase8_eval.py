"""Fixed-budget duplicate-deal screens. These regular match rounds cannot promote a network."""

import math
import statistics

import swarm


def paired_scores(manifests):
    """The sampling unit is one deal with seats exchanged, not an individual game."""
    pairs = {}
    for manifest in manifests:
        if manifest.get("failed"):
            raise ValueError("Failed deals in evaluation")
        for game in manifest["games"]:
            deal, seat = int(game["deal"]), int(game["learner"])
            pair = pairs.setdefault(deal // 2, {})
            if deal in pair:
                raise ValueError(f"Duplicate deal {deal}")
            winner = game["winner"]
            pair[deal] = (seat, 0.5 if winner is None else float(winner == seat))
    if any(len(pair) != 2 or {v[0] for v in pair.values()} != {0, 1} for pair in pairs.values()):
        raise ValueError("Expected complete, seat-swapped pairs")
    return {k: sum(v[1] for v in pair.values()) / 2 for k, pair in pairs.items()}


def interval(scores):
    """Descriptive normal interval over independent deal pairs, also valid for paired deltas."""
    values = list(scores)
    if len(values) < 2:
        raise ValueError("Need at least two deal pairs")
    mean = statistics.mean(values)
    margin = 1.96 * statistics.stdev(values) / math.sqrt(len(values))
    return dict(pairs=len(values), mean=mean, lower=mean - margin, upper=mean + margin)


def results(client, rid, games=None, expected_units=None, metrics=None):
    rows = client.call("GET", f"/rounds/{rid}/results?state=accepted")
    if expected_units is not None:
        # The coordinator rewrites network URLs and deadlines. Check identity, search, deals and suites.
        wanted = {u["id"]: u for u in expected_units}
        for row in rows:
            work = row["work"]
            unit = wanted.pop(work["id"])
            for k in ("learner", "opponents", "seed", "games", "pins"):
                if work[k] != unit[k]:
                    raise ValueError(f"Mismatched {k} on round {rid}")
        if wanted:
            raise ValueError(f"Round {rid} still missing {len(wanted)} accepted units")
    scores = paired_scores(row["manifest"] for row in rows)
    if games is not None and len(scores) * 2 != games:
        raise ValueError(f"Incomplete round {rid}: {len(scores) * 2}/{games}")
    if metrics is not None:
        seconds = sum(r["manifest"]["elapsed_ms"] for r in rows) / 1000
        metrics["accepted_worker_seconds"] = seconds
        metrics["games_per_accepted_worker_hour"] = 7200 * len(scores) / seconds if seconds else None
    return scores


def match_units(
    client, project, run, gen, candidate, opponent, suite_dir, games, seed, size, search, iters, nets=None
):
    if min(size, games) <= 0 or seed % 2 or size % 2 or games % 2:
        raise ValueError("Match units require whole deal pairs")
    nets = {} if nets is None else nets

    def spec(path):
        return f"cfg:policy=ismcts+net={path}+iters={iters}{search}+temp=0"

    units = swarm.make_units(
        client,
        project,
        run,
        gen,
        spec(candidate),
        [(spec(opponent), 1)],
        suite_dir,
        games,
        seed,
        0,
        None,
        nets,
        strict=False,
        unit_games=size,
        obs=6,
    )
    for u in units:
        u.update(kind="match", cost=2.0 * u["games"] / 20)
        u["pins"]["gpu"] = True
    return units


def publish_once(client, units, priority):
    u = units[0]
    for existing in client.call("GET", "/rounds"):
        if all(existing[k] == u[k] for k in ("project", "run", "round")):
            return existing["id"]
    return swarm.publish(client, u["project"], u["run"], u["round"], units, priority=priority)["id"]
