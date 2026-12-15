"""Budgeted, no-replacement replay for Phase 8. All offsets address the unfiltered Data."""

import json
from pathlib import Path

import numpy as np


def _groups(data, dirs):
    """Map deal spans to suite and learner. Historical merged shards predate unit metadata."""
    suite = np.empty(len(data), dtype=object)
    learner = np.full(len(data), "unknown", dtype=object)
    for r, directory in enumerate(dirs):
        rows = np.flatnonzero(data.run == r)
        if not len(rows):
            continue
        games = data.game[rows]
        path = Path(directory) / "replay_units.json"
        if not path.exists():
            name = path.parent.name
            if name.startswith("r") and name[1:].isdigit():
                base = int(name[1:]) * 100_000
                suite[rows] = np.select(
                    [
                        (games >= offset + base) & (games < offset + base + 100_000)
                        for offset in (29_000_000, 40_000_000)
                    ],
                    ["constructed-train-1200", "constructed-2"],
                    default="unknown",
                )
            else:
                suite[rows] = "unknown"
            continue
        units = sorted(json.loads(path.read_text(encoding="utf-8")), key=lambda u: u["seed"])
        starts = np.array([u["seed"] for u in units])
        stops = np.array([u["seed"] + u["games"] for u in units])
        pos = np.searchsorted(starts, games, side="right") - 1
        if not units or (pos < 0).any() or (games >= stops[pos]).any() or (starts[1:] < stops[:-1]).any():
            raise ValueError(f"Missing or overlapping replay unit metadata in {directory}")
        suite[rows] = np.array([u["suite"] for u in units])[pos]
        learner[rows] = np.array([u["learner"] for u in units])[pos]
    labels, group = np.unique(suite, return_inverse=True)
    return labels, group, learner


def _allocate(capacity, weights, budget):
    """Proportional allocation with cap redistribution and largest-remainder rounding."""
    out = np.zeros_like(capacity)
    remaining = min(budget, int(capacity.sum()))
    while remaining:
        free = capacity - out
        mass = weights * free
        exact = remaining * mass / mass.sum()
        add = np.minimum(free, np.floor(exact).astype(int))
        if not add.any():
            add[np.argsort(-exact)[:remaining]] = 1
        out += add
        remaining -= int(add.sum())
    return out


def sample(data, dirs, target, recent_start, rng, decay=0.94, half_life=0, block=512, min_history_frac=0.0):
    """Consume recent strata once (optionally reserving `min_history_frac` for older history) then draw older history by decision age.

    Account for partial blocks exactly. A random circular shift within each stratum
    gives every row equal inclusion probability, including the tail of the last unit.
    """
    labels, suite, learner = _groups(data, dirs)
    key = data.run.astype(np.int64) * len(labels) + suite
    groups, inverse, counts = np.unique(key, return_inverse=True, return_counts=True)
    order = np.argsort(inverse, kind="stable")
    boundaries = np.r_[0, counts.cumsum()]
    age = len(data) - np.bincount(inverse, weights=np.arange(len(data))) / counts
    weight = np.ones(len(groups))
    if half_life > 0:
        weight = np.exp2(-age / half_life)
    elif 0 < decay < 1:
        weight = np.power(decay, age / 100_000)
    recent = groups // len(labels) >= recent_start
    old_cap = int((counts * ~recent).sum())
    eff_target = min(int(target), int(counts.sum()))
    recent_budget = eff_target
    if min_history_frac > 0.0 and old_cap > 0:
        reserve = min(old_cap, int(round(eff_target * float(min_history_frac))))
        recent_budget = max(0, eff_target - reserve)
    quota = _allocate(counts * recent, np.ones_like(weight), recent_budget)
    quota += _allocate(counts * ~recent, np.maximum(weight, 1e-30), eff_target - int(quota.sum()))
    if int(quota.sum()) < eff_target:
        quota += _allocate((counts - quota) * recent, np.ones_like(weight), eff_target - int(quota.sum()))
    spans, stats = [], []
    held = (data.game // 2) % 10 == 0
    for i, code in enumerate(groups):
        rows = order[boundaries[i] : boundaries[i + 1]]
        n = int(quota[i])
        if n == len(rows):
            selected = rows
        elif n:
            rotated = np.roll(rows, int(rng.integers(len(rows))))
            blocks = np.arange(0, len(rows), block)
            rng.shuffle(blocks)
            selected = np.sort(np.concatenate([rotated[j : j + block] for j in blocks])[:n])
        else:
            selected = rows[:0]
        if n:
            for section in np.split(selected, np.flatnonzero(np.diff(selected) != 1) + 1):
                end = int(section[-1]) + 1
                spans.extend((j, min(j + block, end)) for j in range(int(section[0]), end, block))
        run, suite_id = divmod(int(code), len(labels))
        for model in np.unique(learner[rows]):
            available = rows[learner[rows] == model]
            picked = selected[learner[selected] == model]
            train = picked[~held[picked]]
            stats.append(
                dict(
                    round=Path(dirs[run]).name,
                    suite=str(labels[suite_id]),
                    learner=str(model),
                    available=len(available),
                    eligible=int((~held[available]).sum()),
                    selected=len(picked),
                    held_out=int(held[picked].sum()),
                    unique=len(train),
                )
            )
    ranges = np.asarray(spans, dtype=np.int64).reshape(-1, 2)
    rng.shuffle(ranges)
    selected = sum(s["selected"] for s in stats)
    unique = sum(s["unique"] for s in stats)
    if selected != min(target, len(data)) or not unique:
        raise ValueError(f"Invalid replay selection {selected}/{target}, {unique} trainable")
    return ranges, dict(
        requested=int(target), selected=selected, unique=unique, held_out=selected - unique, groups=stats
    )
