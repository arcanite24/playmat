"""Reads what `selfplay` writes (playmat-ai `selfplay::Shard`) and makes padded batches of tensors.

Improvements over the first loader:
- `compact_dir(dir)` merges hundreds of tiny fleet chunk shards into one `merged.*` shard + binary `merged.games.npz`,
  cutting disk read time from ~15 min to ~2-4 s.
- `load_critic=False` skips reading/storing `hid`/`hid_ids` when `Critic` isn't trained (saves ~25% RAM/VRAM).
- IDs are stored in `int16` (`BUCKETS = 4096`) instead of `int32`, halving ID memory.
- Supports optional `qval.f16` (root search Q-value) and computes training-only auxiliary targets (`turns_left`,
  `final_life_diff`) plus inverse-sqrt-game-length value weights (`val_w`).
- `stage_blocks(idx_blocks, dev)` stages a multi-million-decision block subset directly into GPU VRAM in <1 s per
  epoch when a wide replay buffer exceeds VRAM, so every training step stays 100% GPU-resident.
"""

import argparse
from concurrent.futures import ThreadPoolExecutor
import glob
import json
import os
import time

import numpy as np
try:
    import torch
    from model import (
        ACT_F,
        ACT_F_V4,
        ACT_F_V5,
        BELIEF_META_F,
        BELIEF_META_F_V4,
        ENT_F,
        ENT_F_V4,
        ENT_F_V5,
        GLOB_F,
        GLOB_F_V1,
        GLOB_F_V2,
        GLOB_F_V4,
        GLOB_F_V5,
        NO_ENT,
        REL_K,
    )
except ImportError:
    torch = None
    (
        ENT_F_V4, ENT_F_V5, ENT_F,
        GLOB_F_V1, GLOB_F_V2, GLOB_F_V3, GLOB_F_V4, GLOB_F_V5, GLOB_F,
        ACT_F_V4, ACT_F_V5, ACT_F,
        NO_ENT, BELIEF_META_F_V4, BELIEF_META_F, REL_K,
    ) = (
        49, 65, 81,
        65, 81, 89, 97, 113, 129,
        65, 77, 93,
        255, 8, 12, 3,
    )

META = 10
N_ENT, N_ACT, N_HID, N_POOL = 96, 24, 16, 64
# 16-byte aligned `(E, A)` buckets (`T = 1 + E in (32, 64, 112)` -> Cutlass/cuDNN Fused Bias SDPA, 0 recompiles!)
TRAIN_BUCKETS = ((31, 16), (63, 24), (111, 24))

# GLOB_F layout in obs.rs: 17 fitted features (index 13 = (me.java - opp.java)/1000 board permanent score),
# then [turn/10, me.life/20, them.life/20, me.hand/7, them.hand/7, me.lib/40, them.lib/40, me.gy/10, them.gy/10,
# seat_untapped/5, opp_untapped/5, seat_total/5, opp_total/5, ...]
GLOB_BOARD_ADV = 13
GLOB_LIFE_ME = 17 + 1
GLOB_LIFE_OPP = 17 + 2
GLOB_HAND_ME = 17 + 3
GLOB_HAND_OPP = 17 + 4
GLOB_LANDS_ME = 17 + 11
GLOB_LANDS_OPP = 17 + 12

FIXED_COLS = [
    ("meta.i32", np.int32),
    ("logp.f32", np.float32),
    ("glob.f16", np.float16),
    ("ents.f16", np.float16),
    ("ent_ids.u16", np.uint16),
    ("acts.f16", np.float16),
    ("act_ids.u16", np.uint16),
    ("target.f16", np.float16),
    ("hid.f16", np.float16),
    ("hid_ids.u16", np.uint16),
    ("pool.u16", np.uint16),
    ("pool_hand.u8", np.uint8),
]


def _read(path, dtype, count=-1):
    return np.fromfile(path, dtype=dtype, count=count) if os.path.exists(path) else np.zeros(0, dtype)


def _offsets(counts):
    o = np.zeros(len(counts) + 1, np.int64)
    np.cumsum(counts, out=o[1:])
    return o


def _shard_bases(d):
    bases = []
    for meta_path in sorted(glob.glob(os.path.join(d, "*.meta.i32"))):
        base = meta_path[: -len(".meta.i32")]
        if "._" in os.path.basename(base):  # Mac AppleDouble metadata, not a shard
            continue
        bases.append(base)
    return bases


def _read_games_meta(base):
    """Reads (game_ids, results[N, 2], turns[N]) from binary `.games.npz` or `.games.jsonl`."""
    npz_path = base + ".games.npz"
    if os.path.exists(npz_path):
        z = np.load(npz_path)
        return z["game"], z["result"], z["turns"]
    games, results, turns = [], [], []
    jpath = base + ".games.jsonl"
    if os.path.exists(jpath):
        with open(jpath) as f:
            for line in f:
                if not line.strip():
                    continue
                g = json.loads(line)
                games.append(int(g["game"]))
                results.append(g["result"])
                turns.append(int(g.get("turns", 10)))
    return (
        np.asarray(games, dtype=np.int32),
        np.asarray(results, dtype=np.float32).reshape(-1, 2) if results else np.zeros((0, 2), np.float32),
        np.asarray(turns, dtype=np.int16),
    )


def compact_dir(d, delete_chunks=True, min_shards=4, cardtext_path=None):
    """Merges many small shards in `d` into one `merged.*` shard + binary `merged.games.npz`.
    Harmonizes mixed 4k + 32k chunk card IDs before concatenation so 4k CPU chunks are never treated as raw 32k IDs.
    Safe to re-run: if `d` already has <= `min_shards` shards (and `.games.npz` when single), does nothing."""
    bases = _shard_bases(d)
    if not bases:
        return False
    merged_base = os.path.join(d, "merged")
    if len(bases) == 1 and os.path.normpath(bases[0]) == os.path.normpath(merged_base) and os.path.exists(merged_base + ".games.npz"):
        return False
    if len(bases) <= min_shards and all(os.path.exists(b + ".games.npz") for b in bases):
        return False
    t0 = time.time()
    tmp = os.path.join(d, "_compact_tmp")
    any_qval = any(os.path.exists(b + ".qval.f16") for b in bases)
    any_rel = any(os.path.exists(b + ".ent_rel_idx.u8") for b in bases)
    any_v3 = any(os.path.exists(b + ".act_q.f16") for b in bases)
    col_names = [ext for ext, _ in FIXED_COLS]
    if any_qval:
        col_names.append("qval.f16")
    if any_rel:
        col_names += ["ent_rel_idx.u8", "ent_rel_type.u8", "act_ent_idx.u8"]
    if any_v3:
        col_names += ["act_q.f16", "act_n.u16", "belief_meta.f16"]
    max_g_w = GLOB_F_V1
    max_e_w = ENT_F_V4
    max_a_w = ACT_F_V4
    max_h_w = ENT_F_V4
    max_rk = 1
    max_bm_w = BELIEF_META_F_V4
    base_is_32k = {}
    id_exts = ("ent_ids.u16", "act_ids.u16", "pool.u16", "hid_ids.u16")
    for base in bases:
        mp = base + ".meta.i32"
        if not os.path.exists(mp):
            continue
        meta_scan = _read(mp, np.int32).reshape(-1, META)
        cnt = len(meta_scan)
        if cnt == 0:
            continue
        gp = base + ".glob.f16"
        if os.path.exists(gp):
            max_g_w = max(max_g_w, os.path.getsize(gp) // (2 * cnt))
        bmp_s = base + ".belief_meta.f16"
        if os.path.exists(bmp_s):
            max_bm_w = max(max_bm_w, max(BELIEF_META_F_V4, os.path.getsize(bmp_s) // (2 * cnt)))
        ce = int(meta_scan[:, 4].sum())
        ca = int(meta_scan[:, 5].sum())
        ch = int(meta_scan[:, 6].sum())
        if ce > 0 and os.path.exists(base + ".ents.f16"):
            max_e_w = max(max_e_w, os.path.getsize(base + ".ents.f16") // (2 * ce))
        if ca > 0 and os.path.exists(base + ".acts.f16"):
            max_a_w = max(max_a_w, os.path.getsize(base + ".acts.f16") // (2 * ca))
        if ch > 0 and os.path.exists(base + ".hid.f16"):
            max_h_w = max(max_h_w, os.path.getsize(base + ".hid.f16") // (2 * ch))
        if ce > 0 and os.path.exists(base + ".ent_rel_idx.u8"):
            max_rk = max(max_rk, max(1, os.path.getsize(base + ".ent_rel_idx.u8") // ce))
        max_cid_b = 0
        for id_ext in id_exts:
            ip = f"{base}.{id_ext}"
            if os.path.exists(ip) and os.path.getsize(ip) > 0:
                arr_i = _read(ip, np.uint16)
                if len(arr_i) > 0:
                    max_cid_b = max(max_cid_b, int(arr_i.max()))
        bname = os.path.basename(base).lower()
        base_is_32k[base] = bool(max_cid_b >= 4096 or "32k" in bname)

    m4to32 = None
    if base_is_32k and any(base_is_32k.values()) and not all(base_is_32k.values()):
        import cardtext as _ct

        m4to32, _ = _ct.map_4k_to_32k_table(t32_path=cardtext_path)
        n_4k_b = sum(1 for v in base_is_32k.values() if not v)
        n_32k_b = sum(1 for v in base_is_32k.values() if v)
        print(
            f"COMPACT {d}: harmonizing {n_4k_b} legacy 4k chunk(s) -> 32k alongside {n_32k_b} native 32k chunk(s)",
            flush=True,
        )

    out_files = {ext: open(f"{tmp}.{ext}", "wb") for ext in col_names}
    all_games, all_res, all_turns = [], [], []
    n_steps = 0
    try:
        for base in bases:
            meta = _read(base + ".meta.i32", np.int32).reshape(-1, META)
            if len(meta) == 0:
                continue
            n = len(meta)
            n_steps += n
            c_ent_b = int(meta[:, 4].sum())
            c_act_b = int(meta[:, 5].sum())
            c_hid_b = int(meta[:, 6].sum())
            remap_4k = (m4to32 is not None) and (not base_is_32k.get(base, True))
            var_f16_caps = {
                "glob.f16": (n, max_g_w),
                "ents.f16": (c_ent_b, max_e_w),
                "acts.f16": (c_act_b, max_a_w),
                "hid.f16": (c_hid_b, max_h_w),
            }
            for ext, _ in FIXED_COLS:
                p = f"{base}.{ext}"
                if remap_4k and ext in id_exts and os.path.exists(p):
                    if os.path.getsize(p) > 0:
                        arr_id = _read(p, np.uint16)
                        m4to32[np.minimum(arr_id, 4095)].astype(np.uint16).tofile(out_files[ext])
                    continue
                if ext in var_f16_caps and os.path.exists(p):
                    rows_b, target_w = var_f16_caps[ext]
                    if rows_b > 0:
                        cur_w = os.path.getsize(p) // (2 * rows_b)
                        if cur_w != target_w:
                            arr_b = _read(p, np.float16, count=rows_b * cur_w).reshape(rows_b, cur_w)
                            if cur_w < target_w:
                                arr_b = np.concatenate([arr_b, np.zeros((rows_b, target_w - cur_w), dtype=np.float16)], axis=1)
                            else:
                                arr_b = arr_b[:, :target_w]
                            arr_b.tofile(out_files[ext])
                            continue
                if os.path.exists(p):
                    with open(p, "rb") as src:
                        while True:
                            buf = src.read(4 << 20)
                            if not buf:
                                break
                            out_files[ext].write(buf)
            if any_qval:
                qp = f"{base}.qval.f16"
                if os.path.exists(qp):
                    with open(qp, "rb") as src:
                        out_files["qval.f16"].write(src.read())
                else:
                    np.full(n, np.nan, dtype=np.float16).tofile(out_files["qval.f16"])
            if any_rel:
                c_ent = c_ent_b
                c_act = c_act_b
                for ext, fill in [("ent_rel_idx.u8", NO_ENT), ("ent_rel_type.u8", 0)]:
                    rp = f"{base}.{ext}"
                    if os.path.exists(rp) and c_ent > 0:
                        rk_cur = max(1, os.path.getsize(rp) // c_ent)
                        if rk_cur == max_rk:
                            with open(rp, "rb") as src:
                                out_files[ext].write(src.read())
                        else:
                            ra = _read(rp, np.uint8, count=c_ent * rk_cur).reshape(c_ent, rk_cur)
                            if rk_cur < max_rk:
                                ra = np.concatenate([ra, np.full((c_ent, max_rk - rk_cur), fill, dtype=np.uint8)], axis=1)
                            else:
                                ra = ra[:, :max_rk]
                            ra.tofile(out_files[ext])
                    elif c_ent > 0:
                        np.full((c_ent, max_rk), fill, dtype=np.uint8).tofile(out_files[ext])
                aep = f"{base}.act_ent_idx.u8"
                if os.path.exists(aep):
                    with open(aep, "rb") as src:
                        out_files["act_ent_idx.u8"].write(src.read())
                elif c_act > 0:
                    np.full(c_act, NO_ENT, dtype=np.uint8).tofile(out_files["act_ent_idx.u8"])
            if any_v3:
                c_act = int(meta[:, 5].sum())
                for ext, cnt, dt, fill in [
                    ("act_q.f16", c_act, np.float16, np.nan),
                    ("act_n.u16", c_act, np.uint16, 0),
                ]:
                    vp = f"{base}.{ext}"
                    if os.path.exists(vp):
                        with open(vp, "rb") as src:
                            out_files[ext].write(src.read())
                    else:
                        np.full(cnt, fill, dtype=dt).tofile(out_files[ext])
                bmp_c = f"{base}.belief_meta.f16"
                if os.path.exists(bmp_c) and n > 0:
                    cur_bm = max(1, os.path.getsize(bmp_c) // (2 * n))
                    if cur_bm == max_bm_w:
                        with open(bmp_c, "rb") as src:
                            out_files["belief_meta.f16"].write(src.read())
                    else:
                        bma = _read(bmp_c, np.float16, count=n * cur_bm).reshape(n, cur_bm)
                        if cur_bm < max_bm_w:
                            bma = np.concatenate([bma, np.full((n, max_bm_w - cur_bm), np.nan, dtype=np.float16)], axis=1)
                        else:
                            bma = bma[:, :max_bm_w]
                        bma.tofile(out_files["belief_meta.f16"])
                elif n > 0:
                    np.full((n, max_bm_w), np.nan, dtype=np.float16).tofile(out_files["belief_meta.f16"])
            g, r, t = _read_games_meta(base)
            if len(g):
                all_games.append(g)
                all_res.append(r)
                all_turns.append(t)
    finally:
        for f in out_files.values():
            f.close()
    if n_steps == 0:
        for ext in col_names:
            p = f"{tmp}.{ext}"
            if os.path.exists(p):
                os.remove(p)
        return False
    np.savez(
        tmp + ".games.npz",
        game=np.concatenate(all_games) if all_games else np.zeros(0, np.int32),
        result=np.concatenate(all_res) if all_res else np.zeros((0, 2), np.float32),
        turns=np.concatenate(all_turns) if all_turns else np.zeros(0, np.int16),
    )
    # Remove old chunk files before renaming tmp -> merged (note: merged may be one of bases)
    if delete_chunks:
        for base in bases:
            for ext in col_names + ["games.jsonl", "games.npz"]:
                p = f"{base}.{ext}"
                if os.path.exists(p):
                    os.remove(p)
    # Rename atomically, meta.i32 last so a crashed run never looks complete
    for ext in [c for c in col_names if c != "meta.i32"] + ["games.npz", "meta.i32"]:
        os.replace(f"{tmp}.{ext}", f"{merged_base}.{ext}")
    print(f"COMPACT {d}: {len(bases)} shards -> 1 ({n_steps} decisions) in {time.time() - t0:.1f} s", flush=True)
    return True


def repair_mixed_merged_shard(
    d,
    cpu_game_min=29_000_000,
    cpu_mod=100_000,
    cpu_offset=800,
    cardtext_path=None,
):
    """Repairs an already-compacted `merged.*` shard where CPU companion deals (`(game % cpu_mod) >= cpu_offset`)
    recorded 4k FNV-1a card IDs alongside 32k GPU deals (`(game % cpu_mod) < cpu_offset`).
    Idempotent: skips any CPU row that already contains card IDs >= 4096."""
    base = os.path.join(d, "merged")
    mp = base + ".meta.i32"
    if not os.path.exists(mp):
        return 0
    meta = _read(mp, np.int32).reshape(-1, META)
    if len(meta) == 0:
        return 0
    games = meta[:, 0]
    cpu_rows = (games >= int(cpu_game_min)) & ((games % int(cpu_mod)) >= int(cpu_offset))
    if not np.any(cpu_rows):
        return 0

    col_specs = [
        ("ent_ids.u16", meta[:, 4]),
        ("act_ids.u16", meta[:, 5]),
        ("pool.u16", meta[:, 7]),
        ("hid_ids.u16", meta[:, 6]),
    ]
    loaded = {}
    for ext, counts in col_specs:
        p = f"{base}.{ext}"
        if os.path.exists(p) and os.path.getsize(p) > 0:
            arr = _read(p, np.uint16).copy()
            off = _offsets(counts)
            loaded[ext] = (p, arr, off, counts)

    if "ent_ids.u16" not in loaded:
        return 0

    _, ent_arr, ent_off, ent_cnt = loaded["ent_ids.u16"]
    need_rows = np.zeros(len(meta), dtype=bool)
    for i in np.flatnonzero(cpu_rows):
        a, b = int(ent_off[i]), int(ent_off[i + 1])
        if b > a and int(ent_arr[a:b].max()) >= 4096:
            continue
        need_rows[i] = True

    n_fix = int(need_rows.sum())
    if n_fix == 0:
        return 0

    import cardtext as _ct

    m4to32, _ = _ct.map_4k_to_32k_table(t32_path=cardtext_path)
    padded = np.empty(len(meta) + 2, dtype=bool)
    padded[0] = False
    padded[1:-1] = need_rows
    padded[-1] = False
    edges = np.flatnonzero(padded[1:] != padded[:-1]).reshape(-1, 2)

    for ext, (p, arr, off, _) in loaded.items():
        for r0, r1 in edges:
            s0, s1 = int(off[r0]), int(off[r1])
            if s1 > s0:
                arr[s0:s1] = m4to32[np.minimum(arr[s0:s1], 4095)].astype(np.uint16)
        tmp_p = p + ".repair_tmp"
        arr.tofile(tmp_p)
        os.replace(tmp_p, p)

    print(f"REPAIR {d}: mapped 4k -> 32k card IDs across {n_fix}/{len(meta)} CPU decisions", flush=True)
    return n_fix


def filter_poisoned_units_in_merged(d, unit_games=20, max_unit_entropy=0.85):
    """Excises 20-deal unit buckets from a compacted `merged.*` shard whose mean non-trivial policy
    entropy exceeds `max_unit_entropy` (caused by dropped RemoteNet sockets emitting uniform 0.0 logits).
    Idempotent: returns the number of removed decisions (0 if shard is already clean)."""
    base = os.path.join(d, "merged")
    mp = base + ".meta.i32"
    tp = base + ".target.f16"
    if not (os.path.exists(mp) and os.path.exists(tp)):
        return 0
    meta = _read(mp, np.int32).reshape(-1, META)
    n = len(meta)
    if n == 0:
        return 0
    deals = meta[:, 0]
    n_acts = meta[:, 5]
    sum_a = int(n_acts.sum())
    if sum_a == 0:
        return 0
    tgt = _read(tp, np.float16, count=sum_a).astype(np.float32)
    if len(tgt) != sum_a:
        return 0

    step_idx = np.repeat(np.arange(n, dtype=np.int64), n_acts)
    p = np.maximum(tgt, 0.0)
    neg_plogp = np.where(p > 1e-12, -p * np.log(np.maximum(p, 1e-12)), 0.0)
    step_ent = np.bincount(step_idx, weights=neg_plogp, minlength=n)

    nt = n_acts > 1
    if not np.any(nt):
        return 0
    nt_deals = deals[nt]
    nt_ent = step_ent[nt]
    uniq_deals, deal_inv = np.unique(nt_deals, return_inverse=True)
    deal_cnt = np.bincount(deal_inv)
    deal_mean_ent = np.bincount(deal_inv, weights=nt_ent) / np.maximum(deal_cnt, 1)

    ug = max(1, int(unit_games))
    deal_buckets = uniq_deals // ug
    uniq_b, b_inv = np.unique(deal_buckets, return_inverse=True)
    b_games = np.bincount(b_inv)
    b_mean_ent = np.bincount(b_inv, weights=deal_mean_ent) / np.maximum(b_games, 1)

    bad_b = uniq_b[(b_games >= 4) & (b_mean_ent >= float(max_unit_entropy))]
    if len(bad_b) == 0:
        return 0

    row_buckets = deals // ug
    keep_mask = ~np.isin(row_buckets, bad_b)
    n_drop = int((~keep_mask).sum())
    if n_drop == 0:
        return 0
    if not np.any(keep_mask):
        print(f"SANITIZE {d}: ALL {n} decisions ({len(bad_b)} units) exceeded entropy {max_unit_entropy:.2f}", flush=True)
        return n_drop

    ent_mask = np.repeat(keep_mask, meta[:, 4])
    act_mask = np.repeat(keep_mask, meta[:, 5])
    hid_mask = np.repeat(keep_mask, meta[:, 6])
    pool_mask = np.repeat(keep_mask, meta[:, 7])

    sum_e = int(meta[:, 4].sum())
    sum_h = int(meta[:, 6].sum())
    sum_p = int(meta[:, 7].sum())

    col_plan = [
        ("logp.f32", np.float32, n, keep_mask),
        ("glob.f16", np.float16, n, keep_mask),
        ("qval.f16", np.float16, n, keep_mask),
        ("belief_meta.f16", np.float16, n, keep_mask),
        ("ents.f16", np.float16, sum_e, ent_mask),
        ("ent_ids.u16", np.uint16, sum_e, ent_mask),
        ("ent_rel_idx.u8", np.uint8, sum_e, ent_mask),
        ("ent_rel_type.u8", np.uint8, sum_e, ent_mask),
        ("acts.f16", np.float16, sum_a, act_mask),
        ("act_ids.u16", np.uint16, sum_a, act_mask),
        ("target.f16", np.float16, sum_a, act_mask),
        ("act_ent_idx.u8", np.uint8, sum_a, act_mask),
        ("act_q.f16", np.float16, sum_a, act_mask),
        ("act_n.u16", np.uint16, sum_a, act_mask),
        ("hid.f16", np.float16, sum_h, hid_mask),
        ("hid_ids.u16", np.uint16, sum_h, hid_mask),
        ("pool.u16", np.uint16, sum_p, pool_mask),
        ("pool_hand.u8", np.uint8, sum_p, pool_mask),
    ]

    staged = []
    for ext, dt, rows_tot, mask_vec in col_plan:
        p_col = f"{base}.{ext}"
        if not os.path.exists(p_col):
            continue
        if rows_tot == 0 or os.path.getsize(p_col) == 0:
            tmp_col = p_col + ".clean_tmp"
            open(tmp_col, "wb").close()
            staged.append((tmp_col, p_col))
            continue
        raw = _read(p_col, dt).reshape(rows_tot, -1)
        tmp_col = p_col + ".clean_tmp"
        np.ascontiguousarray(raw[mask_vec]).tofile(tmp_col)
        staged.append((tmp_col, p_col))

    npz_p = base + ".games.npz"
    if os.path.exists(npz_p):
        with np.load(npz_p) as z:
            gm = z["game"].copy()
            res_arr = z["result"].copy()
            trn_arr = z["turns"].copy()
        g_keep = ~np.isin(gm // ug, bad_b)
        tmp_npz = base + ".clean_tmp.games.npz"
        np.savez(tmp_npz, game=gm[g_keep], result=res_arr[g_keep], turns=trn_arr[g_keep])
        staged.append((tmp_npz, npz_p))

    tmp_meta = mp + ".clean_tmp"
    np.ascontiguousarray(meta[keep_mask]).tofile(tmp_meta)
    for src_t, dst_t in staged:
        os.replace(src_t, dst_t)
    os.replace(tmp_meta, mp)

    bad_ents = [round(float(b_mean_ent[uniq_b == b][0]), 3) for b in bad_b]
    print(
        f"SANITIZE {d}: removed {len(bad_b)} poisoned units ({n_drop}/{n} decisions, entropies={bad_ents})",
        flush=True,
    )
    return n_drop


def _read_one_shard(args):
    r, base, load_critic, max_steps = args
    meta_path = base + ".meta.i32"
    if not os.path.exists(meta_path):
        return None
    meta_full = _read(meta_path, np.int32).reshape(-1, META)
    total_n = len(meta_full)
    if total_n == 0:
        return None

    # When `max_steps > 0`, sample random COMPLETE games uniformly across the shard up to `max_steps`
    # instead of slicing `[0 : max_steps]` (which biases toward slot_00 and cuts games in half).
    step_mask = None
    kept_games = None
    edges = None
    if 0 < max_steps < total_n:
        uniq_g, g_counts = np.unique(meta_full[:, 0], return_counts=True)
        if len(uniq_g) > 1:
            rng = np.random.default_rng([202607, int(r), int(total_n)])
            perm_g = rng.permutation(len(uniq_g))
            csum = np.cumsum(g_counts[perm_g])
            k_keep = max(1, int(np.searchsorted(csum, max_steps, side="right")))
            kept_games = uniq_g[np.sort(perm_g[:k_keep])]
            step_mask = np.isin(meta_full[:, 0], kept_games)
        else:
            kept_games = uniq_g
            step_mask = np.zeros(total_n, dtype=bool)
            step_mask[:max_steps] = True
        padded = np.empty(total_n + 2, dtype=bool)
        padded[0] = False
        padded[1:-1] = step_mask
        padded[-1] = False
        edges = np.flatnonzero(padded[1:] != padded[:-1]).reshape(-1, 2)
        meta = meta_full[step_mask]
    else:
        meta = meta_full

    n = len(meta)
    c_ent_full = int(meta_full[:, 4].sum())
    c_act_full = int(meta_full[:, 5].sum())
    c_hid_full = int(meta_full[:, 6].sum())
    c_pool_full = int(meta_full[:, 7].sum())
    c_ent = int(meta[:, 4].sum())
    c_act = int(meta[:, 5].sum())
    c_pool = int(meta[:, 7].sum())

    def _slice_fix(arr):
        return arr if step_mask is None else arr[step_mask]

    def _slice_var(flat, counts_full):
        if step_mask is None:
            return flat
        off_f = _offsets(counts_full)
        parts_v = [flat[off_f[a] : off_f[b]] for a, b in edges if off_f[b] > off_f[a]]
        return np.concatenate(parts_v, axis=0) if parts_v else flat[:0]

    def _pad2d(arr, target_w, fill=0):
        if arr.shape[1] == target_w:
            return arr
        if arr.shape[1] > target_w:
            return arr[:, :target_w]
        pad = np.full((len(arr), target_w - arr.shape[1]), fill, dtype=arr.dtype)
        return np.concatenate([arr, pad], axis=1)

    # Auto-detect Obs-v1..v5 feature widths (`glob`, `ents`, `acts`, `hid`, `rel_k`), zero-padding older shards cleanly
    gp = base + ".glob.f16"
    g_w = (os.path.getsize(gp) // (2 * total_n)) if (os.path.exists(gp) and total_n > 0) else GLOB_F
    glob_arr = _pad2d(_slice_fix(_read(gp, np.float16, count=total_n * g_w).reshape(-1, g_w)), GLOB_F, 0)

    ep = base + ".ents.f16"
    e_w = (os.path.getsize(ep) // (2 * c_ent_full)) if (os.path.exists(ep) and c_ent_full > 0) else ENT_F
    ents_raw = _read(ep, np.float16, count=c_ent_full * e_w).reshape(-1, e_w) if c_ent_full > 0 else np.zeros((0, ENT_F), dtype=np.float16)
    ents_arr = _pad2d(_slice_var(ents_raw, meta_full[:, 4]), ENT_F, 0)

    ap_f = base + ".acts.f16"
    a_w = (os.path.getsize(ap_f) // (2 * c_act_full)) if (os.path.exists(ap_f) and c_act_full > 0) else ACT_F
    acts_raw = _read(ap_f, np.float16, count=c_act_full * a_w).reshape(-1, a_w) if c_act_full > 0 else np.zeros((0, ACT_F), dtype=np.float16)
    acts_arr = _pad2d(_slice_var(acts_raw, meta_full[:, 5]), ACT_F, 0)

    rip = base + ".ent_rel_idx.u8"
    if os.path.exists(rip) and c_ent_full > 0:
        rk_i = max(1, os.path.getsize(rip) // c_ent_full)
        eridx_arr = _pad2d(
            _slice_var(_read(rip, np.uint8, count=c_ent_full * rk_i).reshape(-1, rk_i), meta_full[:, 4]),
            REL_K,
            NO_ENT,
        )
    else:
        eridx_arr = np.full((c_ent, REL_K), NO_ENT, dtype=np.uint8)

    rtp = base + ".ent_rel_type.u8"
    if os.path.exists(rtp) and c_ent_full > 0:
        rk_t = max(1, os.path.getsize(rtp) // c_ent_full)
        ertyp_arr = _pad2d(
            _slice_var(_read(rtp, np.uint8, count=c_ent_full * rk_t).reshape(-1, rk_t), meta_full[:, 4]),
            REL_K,
            0,
        )
    else:
        ertyp_arr = np.zeros((c_ent, REL_K), dtype=np.uint8)

    d = {
        "r": r,
        "meta": meta,
        "logp": _slice_fix(_read(base + ".logp.f32", np.float32, count=total_n)),
        "glob": glob_arr,
        "ents": ents_arr,
        "ent_ids": _slice_var(_read(base + ".ent_ids.u16", np.uint16, count=c_ent_full), meta_full[:, 4]),
        "ent_rel_idx": eridx_arr,
        "ent_rel_type": ertyp_arr,
        "acts": acts_arr,
        "act_ids": _slice_var(_read(base + ".act_ids.u16", np.uint16, count=c_act_full), meta_full[:, 5]),
        "act_ent_idx": _slice_var(_read(base + ".act_ent_idx.u8", np.uint8, count=c_act_full), meta_full[:, 5])
        if os.path.exists(base + ".act_ent_idx.u8")
        else np.full(c_act, NO_ENT, dtype=np.uint8),
        "target": _slice_var(_read(base + ".target.f16", np.float16, count=c_act_full), meta_full[:, 5]),
        "pool": _slice_var(_read(base + ".pool.u16", np.uint16, count=c_pool_full), meta_full[:, 7]),
        "pool_hand": _slice_var(_read(base + ".pool_hand.u8", np.uint8, count=c_pool_full), meta_full[:, 7]),
    }
    qp = base + ".qval.f16"
    d["qval"] = _slice_fix(_read(qp, np.float16, count=total_n)) if os.path.exists(qp) else np.full(n, np.nan, dtype=np.float16)
    aqp = base + ".act_q.f16"
    d["act_q"] = _slice_var(_read(aqp, np.float16, count=c_act_full), meta_full[:, 5]) if os.path.exists(aqp) else np.full(c_act, np.nan, dtype=np.float16)
    anp = base + ".act_n.u16"
    d["act_n"] = _slice_var(_read(anp, np.uint16, count=c_act_full), meta_full[:, 5]) if os.path.exists(anp) else np.zeros(c_act, dtype=np.uint16)
    bmp = base + ".belief_meta.f16"
    if os.path.exists(bmp) and total_n > 0 and g_w >= GLOB_F_V4:
        bm_w = max(1, os.path.getsize(bmp) // (2 * total_n))
        bm_raw = _slice_fix(_read(bmp, np.float16, count=total_n * bm_w).reshape(-1, bm_w))
        d["belief_meta"] = _pad2d(bm_raw, BELIEF_META_F, np.nan)
    else:
        d["belief_meta"] = np.full((n, BELIEF_META_F), np.nan, dtype=np.float16)
    if load_critic:
        hp = base + ".hid.f16"
        h_w = (os.path.getsize(hp) // (2 * c_hid_full)) if (os.path.exists(hp) and c_hid_full > 0) else ENT_F
        hid_raw = _read(hp, np.float16, count=c_hid_full * h_w).reshape(-1, h_w) if c_hid_full > 0 else np.zeros((0, ENT_F), dtype=np.float16)
        d["hid"] = _pad2d(_slice_var(hid_raw, meta_full[:, 6]), ENT_F, 0)
        d["hid_ids"] = _slice_var(_read(base + ".hid_ids.u16", np.uint16, count=c_hid_full), meta_full[:, 6])
    games, results, turns = _read_games_meta(base)
    if kept_games is not None and len(games) > 0:
        gm = np.isin(games, kept_games)
        if gm.any():
            games, results, turns = games[gm], results[gm], turns[gm]
    d["games"], d["results"], d["turns"] = games, results, turns
    max_cid = 0
    for k in ("ent_ids", "act_ids", "pool", "hid_ids"):
        arr_k = d.get(k)
        if arr_k is not None and len(arr_k) > 0:
            max_cid = max(max_cid, int(arr_k.max()))
    dir_tag = os.path.basename(os.path.dirname(os.path.abspath(base))).lower()
    d["is_32k"] = bool(max_cid >= 4096 or "32k" in dir_tag)
    return d


class Data:
    """Every decision in the shards under `dirs`, with each game's result and derived auxiliary targets."""

    def __init__(
        self,
        dirs,
        load_critic=True,
        workers=8,
        max_per_dir=0,
        max_old_per_dir=0,
        policy_recent=0,
        td_lambda=0.0,
        target_buckets=0,
        cardtext_path=None,
    ):
        self.load_critic = load_critic
        self.num_dirs = len(dirs)
        self.card_buckets = int(target_buckets)
        pol_min = max(0, len(dirs) - policy_recent) if policy_recent > 0 else 0
        tasks = []
        for r, d in enumerate(dirs):
            bases = _shard_bases(d)
            if not bases:
                continue
            lim = max_old_per_dir if (max_old_per_dir > 0 and r < pol_min) else max_per_dir
            per_shard = (lim + len(bases) - 1) // len(bases) if lim > 0 else 0
            for base in bases:
                tasks.append((r, base, load_critic, per_shard))
        if workers > 1 and len(tasks) > 4:
            with ThreadPoolExecutor(max_workers=min(workers, len(tasks))) as ex:
                parts = [p for p in ex.map(_read_one_shard, tasks) if p is not None]
        else:
            parts = [p for p in (_read_one_shard(t) for t in tasks) if p is not None]

        # Optional automatic card-ID vocabulary harmonization (4k <-> 32k) across mixed historical + Phase 7 shards
        if self.card_buckets in (4096, 32768) and parts:
            id_cols = ["ent_ids", "act_ids", "pool"] + (["hid_ids"] if load_critic else [])
            if self.card_buckets == 32768:
                need_4_to_32 = [p for p in parts if not p.get("is_32k", False)]
                if need_4_to_32:
                    import cardtext as _ct

                    m4to32, _ = _ct.map_4k_to_32k_table(t32_path=cardtext_path)
                    for p in need_4_to_32:
                        for ck in id_cols:
                            arr = p[ck]
                            if len(arr) > 0:
                                p[ck] = m4to32[np.minimum(arr, 4095)]
                    n_nat = len(parts) - len(need_4_to_32)
                    print(
                        f"DATA card-ID harmonize -> 32k: mapped {len(need_4_to_32)} legacy 4k shards, kept {n_nat} native 32k shards",
                        flush=True,
                    )
            elif self.card_buckets == 4096:
                need_32_to_4 = [p for p in parts if p.get("is_32k", False)]
                if need_32_to_4:
                    import cardtext as _ct

                    m32to4 = _ct.map_32k_to_4k_table()
                    for p in need_32_to_4:
                        for ck in id_cols:
                            arr = p[ck]
                            if len(arr) > 0:
                                p[ck] = m32to4[np.minimum(arr, 32767)]
                    n_nat = len(parts) - len(need_32_to_4)
                    print(
                        f"DATA card-ID harmonize -> 4k: mapped {len(need_32_to_4)} 32k shards, kept {n_nat} native 4k shards",
                        flush=True,
                    )

        col_keys = [
            "meta", "logp", "glob", "ents", "ent_ids", "ent_rel_idx", "ent_rel_type",
            "acts", "act_ids", "act_ent_idx", "target", "act_q", "act_n", "pool", "pool_hand", "qval", "belief_meta",
        ]
        if load_critic:
            col_keys += ["hid", "hid_ids"]
        for k in col_keys:
            vals = [p[k] for p in parts]
            setattr(self, k, np.concatenate(vals) if vals else np.zeros(0))
        if not load_critic:
            self.hid = np.zeros((0, ENT_F), dtype=np.float16)
            self.hid_ids = np.zeros(0, dtype=np.uint16)

        self.run = np.concatenate([np.full(len(p["meta"]), p["r"], np.int32) for p in parts]) if parts else np.zeros(0, np.int32)
        m = self.meta
        self.n = len(m)
        if self.n == 0:
            raise ValueError(f"no decisions found in {dirs}")
        self.game, self.seat, self.turn, self.chosen = m[:, 0], m[:, 1], m[:, 2], m[:, 3]
        self.n_ent, self.n_act, self.n_hid, self.n_pool = m[:, 4], m[:, 5], m[:, 6], m[:, 7]
        if not load_critic:
            self.n_hid = np.zeros_like(self.n_hid)
        self.qkind, self.tag = m[:, 8], m[:, 9]
        self.ent_off, self.act_off = _offsets(self.n_ent), _offsets(self.n_act)
        self.hid_off, self.pool_off = _offsets(self.n_hid), _offsets(self.n_pool)

        # Vectorized lookup of game result & turn count per decision (no Python loop over 7M steps!)
        res_map = {}
        turn_map = {}
        infos = {}
        for p in parts:
            r = p["r"]
            for g, res, trn in zip(p["games"].tolist(), p["results"].tolist(), p["turns"].tolist()):
                k = (r, g)
                res_map[k] = res
                turn_map[k] = trn
                infos[k] = {"game": g, "result": res, "turns": trn}
        self.infos = infos

        # Map each decision's (run, game) to an integer index in a compact table
        game_key = self.run.astype(np.int64) * 10**9 + self.game.astype(np.int64)
        uniq_keys, inv = np.unique(game_key, return_inverse=True)
        u_run = uniq_keys // 10**9
        u_game = uniq_keys % 10**9
        u_res = np.array([res_map[(int(r), int(g))] for r, g in zip(u_run, u_game)], dtype=np.float32)
        u_turns = np.array([turn_map[(int(r), int(g))] for r, g in zip(u_run, u_game)], dtype=np.float32)
        self.z = u_res[inv, self.seat].astype(np.float32)
        g_turns = u_turns[inv]
        self.turns_left = np.clip((g_turns - self.turn.astype(np.float32)) / 15.0, 0.0, 2.0).astype(np.float32)

        # Inverse-sqrt game-length weights for value loss, capped at 8.0 total weight per game (sqrt(64))
        # so pathological 400+ step combo/stall loops never dominate training or evaluation
        counts = np.bincount(inv).astype(np.float32)
        c_row = np.maximum(counts[inv], 1.0)
        w = np.minimum(1.0 / np.sqrt(c_row), 8.0 / c_row)
        self.val_w = (w / w.mean()).astype(np.float32)
        gw = 1.0 / c_row
        self.game_val_w = (gw / gw.mean()).astype(np.float32)

        # Auxiliary target 2: seat's life differential at the final recorded step of the game
        # Last step per (run, game, seat): overwrite in forward order (within each shard games are chronological)
        seat_key = game_key * 2 + self.seat.astype(np.int64)
        _, s_inv = np.unique(seat_key, return_inverse=True)
        life_diff = (self.glob[:, GLOB_LIFE_ME].astype(np.float32) - self.glob[:, GLOB_LIFE_OPP].astype(np.float32))
        last_life = np.zeros(s_inv.max() + 1, dtype=np.float32)
        last_life[s_inv] = life_diff
        self.final_life_diff = np.clip(last_life[s_inv], -2.0, 2.0).astype(np.float32)
        # Auxiliary targets 3..8 (KataGo-style short-horizon deltas + Big-Mana/lethal auxiliary supervision)
        board_adv = (
            self.glob[:, GLOB_HAND_ME].astype(np.float32) - self.glob[:, GLOB_HAND_OPP].astype(np.float32)
        ) + 0.5 * self.glob[:, GLOB_BOARD_ADV].astype(np.float32)
        lands_me = self.glob[:, GLOB_LANDS_ME].astype(np.float32)
        lands_opp = self.glob[:, GLOB_LANDS_OPP].astype(np.float32)
        board_raw = self.glob[:, GLOB_BOARD_ADV].astype(np.float32)
        s_ord = np.argsort(seat_key, kind="mergesort")
        sk_ord = seat_key[s_ord]
        same_n = np.empty(len(sk_ord), dtype=bool)
        same_n[:-1] = sk_ord[:-1] == sk_ord[1:]
        same_n[-1] = False
        ld_ord = life_diff[s_ord]
        ba_ord = board_adv[s_ord]
        lm_ord = lands_me[s_ord]
        lo_ord = lands_opp[s_ord]
        br_ord = board_raw[s_ord]
        nld = np.zeros(len(sk_ord), dtype=np.float32)
        nbd = np.zeros(len(sk_ord), dtype=np.float32)
        nmd = np.zeros(len(sk_ord), dtype=np.float32)
        omb = np.zeros(len(sk_ord), dtype=np.float32)
        nld[:-1] = np.where(same_n[:-1], ld_ord[1:] - ld_ord[:-1], 0.0)
        nbd[:-1] = np.where(same_n[:-1], ba_ord[1:] - ba_ord[:-1], 0.0)
        nmd[:-1] = np.where(same_n[:-1], lm_ord[1:] - lm_ord[:-1], 0.0)
        omb[:-1] = np.where(same_n[:-1], (lo_ord[1:] - lo_ord[:-1]) - 0.5 * (br_ord[1:] - br_ord[:-1]), 0.0)
        self.next_life_delta = np.empty(len(sk_ord), dtype=np.float32)
        self.next_board_delta = np.empty(len(sk_ord), dtype=np.float32)
        self.next_mana_delta = np.empty(len(sk_ord), dtype=np.float32)
        self.opp_mana_board_jump = np.empty(len(sk_ord), dtype=np.float32)
        self.next_life_delta[s_ord] = np.clip(nld, -1.0, 1.0)
        self.next_board_delta[s_ord] = np.clip(nbd, -1.0, 1.0)
        self.next_mana_delta[s_ord] = np.clip(nmd, -1.0, 1.0)
        self.opp_mana_board_jump[s_ord] = np.clip(omb, -1.0, 1.0)
        rem_turns = g_turns - self.turn.astype(np.float32)
        signed_z = 2.0 * self.z - 1.0
        self.lethal_2t = np.where(rem_turns <= 2.0, signed_z, 0.0).astype(np.float32)
        self.outcome_margin = (signed_z * (0.5 + 0.5 * np.abs(np.clip(self.final_life_diff, -1.0, 1.0)))).astype(np.float32)

        # Forward-looking TD(lambda) value target across each (run, game, seat) trajectory via O(N log L) suffix scan.
        # G_t = (1 - lam) * q_{t+1} + lam * G_{t+1} when next step has finite search Q, else G_{t+1}; G_{T-1} = z.
        if td_lambda > 0.0:
            order = np.argsort(seat_key, kind="mergesort")
            sk = seat_key[order]
            qv_s = self.qval[order].astype(np.float32)
            zv_s = self.z[order]
            n_all = len(sk)
            same_next = np.empty(n_all, dtype=bool)
            same_next[:-1] = sk[:-1] == sk[1:]
            same_next[-1] = False
            next_q = np.empty(n_all, dtype=np.float32)
            next_q[:-1] = qv_s[1:]
            next_q[-1] = np.nan
            has_nq = same_next & np.isfinite(next_q)
            nq_safe = np.where(has_nq, np.clip(next_q, 0.0, 1.0), 0.0)
            lam = float(td_lambda)
            a = np.where(has_nq, lam, np.where(same_next, 1.0, 0.0)).astype(np.float32)
            b = np.where(has_nq, (1.0 - lam) * nq_safe, np.where(same_next, 0.0, zv_s)).astype(np.float32)
            step = 1
            while step < n_all:
                b[:-step] = b[:-step] + a[:-step] * b[step:]
                a[:-step] = a[:-step] * a[step:]
                if not np.any(a > 1e-6):
                    break
                step <<= 1
            z_td = np.empty(n_all, dtype=np.float32)
            z_td[order] = np.clip(b, 0.0, 1.0)
            self.z_td = z_td
        else:
            self.z_td = self.z

        self.oracle_v = None
        self.oracle_probs = None
        self.oracle_act_q = None
        self.store = None
        self.store_dev = None
        self._pinned = False

    def place(self, dev, budget_gb=12.0, pin_cpu=False):
        """Puts the columns in torch tensors: on `dev` when it is a GPU and they fit in `budget_gb`, else on CPU."""
        cols = {
            "glob": self.glob,
            "ents": self.ents,
            "ent_ids": np.ascontiguousarray(self.ent_ids).view(np.int16),
            "ent_rel_idx": self.ent_rel_idx,
            "ent_rel_type": self.ent_rel_type,
            "acts": self.acts,
            "act_ids": np.ascontiguousarray(self.act_ids).view(np.int16),
            "act_ent_idx": self.act_ent_idx,
            "target": self.target,
            "act_q": self.act_q,
            "act_n": self.act_n.astype(np.int32),
            "pool": np.ascontiguousarray(self.pool).view(np.int16),
            "pool_hand": self.pool_hand,
            "chosen": self.chosen.astype(np.int64),
            "logp": self.logp,
            "z": self.z,
            "z_td": self.z_td,
            "qval": self.qval,
            "turns_left": self.turns_left,
            "final_life_diff": self.final_life_diff,
            "next_life_delta": self.next_life_delta,
            "next_board_delta": self.next_board_delta,
            "lethal_2t": self.lethal_2t,
            "next_mana_delta": self.next_mana_delta,
            "outcome_margin": self.outcome_margin,
            "opp_mana_board_jump": self.opp_mana_board_jump,
            "belief_meta": self.belief_meta,
            "val_w": self.val_w,
            "game_val_w": self.game_val_w,
            "run": self.run,
            "game": self.game,
        }
        if self.oracle_v is not None:
            cols["oracle_v"] = self.oracle_v
        if self.oracle_probs is not None:
            cols["oracle_probs"] = self.oracle_probs
        if self.oracle_act_q is not None:
            cols["oracle_act_q"] = self.oracle_act_q
        if self.load_critic:
            cols["hid"] = self.hid
            cols["hid_ids"] = np.ascontiguousarray(self.hid_ids).view(np.int16)
        for k in ["ent", "act", "pool"] + (["hid"] if self.load_critic else []):
            cols[k + "_off"] = getattr(self, k + "_off")
            cols["n_" + k] = getattr(self, "n_" + k).astype(np.int64)
        size = sum(a.nbytes for a in cols.values()) / 2**30
        dev = torch.device(dev)
        where = dev if dev.type == "cuda" and size <= budget_gb else torch.device("cpu")
        self.store = {}
        # Never pin >4 GB on CPU: pin_memory() duplicates the entire dataset in unswappable mlock RAM,
        # which OOMs 53 GB Colab L4 hosts when staging 18+ GB multi-round datasets onto GPU in chunks.
        pinned_ok = bool(where.type == "cpu" and pin_cpu and dev.type == "cuda" and size <= 4.0)
        for k, a in cols.items():
            t = torch.from_numpy(np.ascontiguousarray(a))
            if where.type == "cuda":
                t = t.to(where)
            elif pinned_ok:
                try:
                    t = t.pin_memory()
                except RuntimeError:
                    pinned_ok = False
            self.store[k] = t
        self.store_dev = where
        self._pinned = pinned_ok
        return where, size

    def stage_blocks(self, block_starts, block_len, dev):
        """Packs contiguous decision blocks `[s : s + block_len]` straight into a compact GPU-resident `StagedData`.
        Avoids scattered gather on CPU: copying 2M decisions in 512-step blocks takes <0.5 s over PCIe."""
        dev = torch.device(dev)
        # Balanced replay passes explicit half-open spans, including partial suite tails.
        ranges = ([(int(a), int(b)) for a, b in block_starts] if block_len is None else
                  [(int(s), min(int(s) + block_len, self.n)) for s in block_starts])
        ranges = [(a, b) for a, b in ranges if b > a]

        def cat_fixed(arr):
            return np.concatenate([arr[a:b] for a, b in ranges])

        def cat_var(flat, off, counts):
            c = np.concatenate([counts[a:b] for a, b in ranges])
            slices = [flat[off[a] : off[b]] for a, b in ranges]
            f = np.concatenate(slices) if slices else flat[:0]
            return f, _offsets(c), c.astype(np.int64)

        ents, ent_off, n_ent = cat_var(self.ents, self.ent_off, self.n_ent)
        eids, _, _ = cat_var(self.ent_ids, self.ent_off, self.n_ent)
        eridx, _, _ = cat_var(self.ent_rel_idx, self.ent_off, self.n_ent)
        ertyp, _, _ = cat_var(self.ent_rel_type, self.ent_off, self.n_ent)
        acts, act_off, n_act = cat_var(self.acts, self.act_off, self.n_act)
        aids, _, _ = cat_var(self.act_ids, self.act_off, self.n_act)
        aent, _, _ = cat_var(self.act_ent_idx, self.act_off, self.n_act)
        tgt, _, _ = cat_var(self.target, self.act_off, self.n_act)
        act_q, _, _ = cat_var(self.act_q, self.act_off, self.n_act)
        act_n, _, _ = cat_var(self.act_n, self.act_off, self.n_act)
        pool, pool_off, n_pool = cat_var(self.pool, self.pool_off, self.n_pool)
        ph, _, _ = cat_var(self.pool_hand, self.pool_off, self.n_pool)

        cols = {
            "glob": cat_fixed(self.glob),
            "ents": ents,
            "ent_ids": np.ascontiguousarray(eids).view(np.int16),
            "ent_rel_idx": eridx,
            "ent_rel_type": ertyp,
            "ent_off": ent_off,
            "n_ent": n_ent,
            "acts": acts,
            "act_ids": np.ascontiguousarray(aids).view(np.int16),
            "act_ent_idx": aent,
            "target": tgt,
            "act_q": act_q,
            "act_n": act_n.astype(np.int32),
            "act_off": act_off,
            "n_act": n_act,
            "pool": np.ascontiguousarray(pool).view(np.int16),
            "pool_hand": ph,
            "pool_off": pool_off,
            "n_pool": n_pool,
            "chosen": cat_fixed(self.chosen).astype(np.int64),
            "logp": cat_fixed(self.logp),
            "z": cat_fixed(self.z),
            "z_td": cat_fixed(self.z_td),
            "qval": cat_fixed(self.qval),
            "turns_left": cat_fixed(self.turns_left),
            "final_life_diff": cat_fixed(self.final_life_diff),
            "next_life_delta": cat_fixed(self.next_life_delta),
            "next_board_delta": cat_fixed(self.next_board_delta),
            "lethal_2t": cat_fixed(self.lethal_2t),
            "next_mana_delta": cat_fixed(self.next_mana_delta),
            "outcome_margin": cat_fixed(self.outcome_margin),
            "opp_mana_board_jump": cat_fixed(self.opp_mana_board_jump),
            "belief_meta": cat_fixed(self.belief_meta),
            "val_w": cat_fixed(self.val_w),
            "game_val_w": cat_fixed(self.game_val_w),
            "run": cat_fixed(self.run),
            "game": cat_fixed(self.game),
        }
        if self.oracle_v is not None:
            cols["oracle_v"] = cat_fixed(self.oracle_v)
        if self.oracle_probs is not None:
            cols["oracle_probs"] = cat_fixed(self.oracle_probs)
        if self.oracle_act_q is not None:
            oaq, _, _ = cat_var(self.oracle_act_q, self.act_off, self.n_act)
            cols["oracle_act_q"] = oaq
        if self.load_critic:
            hid, hid_off, n_hid = cat_var(self.hid, self.hid_off, self.n_hid)
            hids, _, _ = cat_var(self.hid_ids, self.hid_off, self.n_hid)
            cols.update({"hid": hid, "hid_ids": np.ascontiguousarray(hids).view(np.int16), "hid_off": hid_off, "n_hid": n_hid})
        store = {k: torch.from_numpy(np.ascontiguousarray(v)).to(dev) for k, v in cols.items()}
        return _View(store, dev, self.load_critic, len(cols["z"]))

    def _tgather(self, col, k, idx, width):
        pos, mask, w = _group_index(self.store, k, idx, width, trim=True)
        return _gather_col(self.store, col, pos, len(idx), w), mask

    def batch(self, idx, device, trim=None, max_e=None, max_a=None, feat_dtype=None):
        """The decisions `idx` as tensors on `device`, padded to fixed static widths on CUDA (0 syncs) or batch max."""
        if self.store is None:
            self.place("cpu")
        elif self.oracle_v is not None and "oracle_v" not in self.store:
            self.store["oracle_v"] = torch.from_numpy(np.ascontiguousarray(self.oracle_v)).to(self.store_dev)
            if self.oracle_probs is not None:
                self.store["oracle_probs"] = torch.from_numpy(np.ascontiguousarray(self.oracle_probs)).to(self.store_dev)
            if self.oracle_act_q is not None:
                self.store["oracle_act_q"] = torch.from_numpy(np.ascontiguousarray(self.oracle_act_q)).to(self.store_dev)
        return _batch_from_store(
            self.store, self.store_dev, self.load_critic, idx, device,
            trim=trim, max_e=max_e, max_a=max_a, feat_dtype=feat_dtype,
        )

    @staticmethod
    def _pad(raw):
        return _pad_raw(raw)

    def __len__(self):
        return self.n

    @staticmethod
    def _gather(flat, off, counts, idx, width):
        """Rows `off[i]..off[i]+counts[i]` of `flat` for each i in idx, padded to `width`: values and a mask"""
        j = np.arange(width)
        c = np.minimum(counts[idx], width)
        mask = j[None, :] < c[:, None]
        pos = np.where(mask, off[idx][:, None] + j[None, :], 0)
        if len(flat) == 0:
            shape = (len(idx), width) + flat.shape[1:]
            return np.zeros(shape, flat.dtype), mask
        return flat[pos], mask

    def batch_np(self, idx, device):
        t = lambda a, dt=torch.float32: torch.from_numpy(np.ascontiguousarray(a)).to(device=device, dtype=dt)
        ents, em = self._gather(self.ents, self.ent_off, self.n_ent, idx, N_ENT)
        eids, _ = self._gather(self.ent_ids, self.ent_off, self.n_ent, idx, N_ENT)
        eridx, _ = self._gather(self.ent_rel_idx, self.ent_off, self.n_ent, idx, N_ENT)
        ertyp, _ = self._gather(self.ent_rel_type, self.ent_off, self.n_ent, idx, N_ENT)
        acts, am = self._gather(self.acts, self.act_off, self.n_act, idx, N_ACT)
        aids, _ = self._gather(self.act_ids, self.act_off, self.n_act, idx, N_ACT)
        aent, _ = self._gather(self.act_ent_idx, self.act_off, self.n_act, idx, N_ACT)
        tgt, _ = self._gather(self.target, self.act_off, self.n_act, idx, N_ACT)
        act_q, _ = self._gather(self.act_q, self.act_off, self.n_act, idx, N_ACT)
        act_n, _ = self._gather(self.act_n, self.act_off, self.n_act, idx, N_ACT)
        hid, hm = self._gather(self.hid, self.hid_off, self.n_hid, idx, N_HID)
        hids, _ = self._gather(self.hid_ids, self.hid_off, self.n_hid, idx, N_HID)
        pool, pm = self._gather(self.pool, self.pool_off, self.n_pool, idx, N_POOL)
        ph, _ = self._gather(self.pool_hand, self.pool_off, self.n_pool, idx, N_POOL)
        tgt = np.where(am, tgt.astype(np.float32), 0)
        tgt = tgt / np.maximum(tgt.sum(1, keepdims=True), 1e-6)
        em_rel = em[..., None] if eridx.ndim == 3 else em
        res_b = {
            "glob": t(self.glob[idx]),
            "ents": t(ents * em[..., None]),
            "ent_ids": t(eids * em, torch.long),
            "ent_mask": t(em, torch.bool),
            "ent_rel_idx": t(np.where(em_rel, eridx, NO_ENT), torch.long),
            "ent_rel_type": t(np.where(em_rel, ertyp, 0), torch.long),
            "acts": t(acts * am[..., None]),
            "act_ids": t(aids * am, torch.long),
            "act_mask": t(am, torch.bool),
            "act_ent_idx": t(np.where(am, aent, NO_ENT), torch.long),
            "target": t(tgt),
            "act_q": t(np.where(am, act_q.astype(np.float32), np.nan)),
            "act_n": t(act_n * am, torch.long),
            "chosen": t(np.minimum(self.chosen[idx], N_ACT - 1), torch.long),
            "logp": t(self.logp[idx]),
            "hid": t(hid * hm[..., None]),
            "hid_ids": t(hids * hm, torch.long),
            "hid_mask": t(hm, torch.bool),
            "pool": t(pool * pm, torch.long),
            "pool_hand": t(ph * pm),
            "pool_mask": t(pm, torch.bool),
            "z": t(self.z[idx]),
            "z_td": t(self.z_td[idx]),
            "qval": t(self.qval[idx]),
            "turns_left": t(self.turns_left[idx]),
            "final_life_diff": t(self.final_life_diff[idx]),
            "next_life_delta": t(self.next_life_delta[idx]),
            "next_board_delta": t(self.next_board_delta[idx]),
            "lethal_2t": t(self.lethal_2t[idx]),
            "next_mana_delta": t(self.next_mana_delta[idx]),
            "outcome_margin": t(self.outcome_margin[idx]),
            "opp_mana_board_jump": t(self.opp_mana_board_jump[idx]),
            "belief_meta": t(self.belief_meta[idx]),
            "val_w": t(self.val_w[idx]),
            "game_val_w": t(self.game_val_w[idx]),
            "run": t(self.run[idx], torch.long),
        }
        if self.oracle_v is not None:
            res_b["oracle_v"] = t(self.oracle_v[idx])
        if self.oracle_probs is not None:
            res_b["oracle_probs"] = t(self.oracle_probs[idx])
        if self.oracle_act_q is not None:
            oaq, _ = self._gather(self.oracle_act_q, self.act_off, self.n_act, idx, N_ACT)
            res_b["oracle_act_q"] = t(np.where(am, oaq.astype(np.float32), np.nan))
        return res_b

    def batch_np_oracle(self, idx, device, max_tot_e=None, max_a=None, feat_dtype=None):
        """Lightweight tightly-trimmed (or static-bucketed) batch gather for frozen Oracle target precomputation."""
        fd = torch.float32 if feat_dtype is None else feat_dtype
        t = lambda a, dt=fd: torch.from_numpy(np.ascontiguousarray(a)).to(device=device, dtype=dt)
        raw_h = min(N_HID, int(self.n_hid[idx].max())) if self.load_critic and len(self.hid) > 0 else 0
        if max_tot_e is not None:
            w_h = min(N_HID, raw_h)
            w_e = max(1, int(max_tot_e) - w_h)
        else:
            w_h = raw_h
            w_e = max(1, min(N_ENT, int(self.n_ent[idx].max())))
        w_a = int(max_a) if max_a is not None else max(1, min(N_ACT, int(self.n_act[idx].max())))
        ents, em = self._gather(self.ents, self.ent_off, self.n_ent, idx, w_e)
        eids, _ = self._gather(self.ent_ids, self.ent_off, self.n_ent, idx, w_e)
        eridx, _ = self._gather(self.ent_rel_idx, self.ent_off, self.n_ent, idx, w_e)
        ertyp, _ = self._gather(self.ent_rel_type, self.ent_off, self.n_ent, idx, w_e)
        acts, am = self._gather(self.acts, self.act_off, self.n_act, idx, w_a)
        aids, _ = self._gather(self.act_ids, self.act_off, self.n_act, idx, w_a)
        aent, _ = self._gather(self.act_ent_idx, self.act_off, self.n_act, idx, w_a)
        em_rel = em[..., None] if eridx.ndim == 3 else em
        res_b = {
            "glob": t(self.glob[idx]),
            "ents": t(ents * em[..., None]),
            "ent_ids": t(eids * em, torch.long),
            "ent_mask": t(em, torch.bool),
            "ent_rel_idx": t(np.where(em_rel, eridx, NO_ENT), torch.long),
            "ent_rel_type": t(np.where(em_rel, ertyp, 0), torch.long),
            "acts": t(acts * am[..., None]),
            "act_ids": t(aids * am, torch.long),
            "act_mask": t(am, torch.bool),
            "act_ent_idx": t(np.where(am, aent, NO_ENT), torch.long),
        }
        if w_h > 0:
            hid, hm = self._gather(self.hid, self.hid_off, self.n_hid, idx, w_h)
            hids, _ = self._gather(self.hid_ids, self.hid_off, self.n_hid, idx, w_h)
            res_b["hid"] = t(hid * hm[..., None])
            res_b["hid_ids"] = t(hids * hm, torch.long)
            res_b["hid_mask"] = t(hm, torch.bool)
        return res_b


class _View:
    """A GPU-staged subset of `Data`, exposing the same `.batch(idx, dev)` interface."""

    def __init__(self, store, dev, load_critic, n):
        self.store = store
        self.store_dev = dev
        self.load_critic = load_critic
        self.n = n

    def __len__(self):
        return self.n

    def batch(self, idx, device, trim=None, max_e=None, max_a=None, feat_dtype=None):
        return _batch_from_store(
            self.store, self.store_dev, self.load_critic, idx, device,
            trim=trim, max_e=max_e, max_a=max_a, feat_dtype=feat_dtype,
        )


def _group_index(st, k, idx, width, trim=False):
    c = st["n_" + k][idx].clamp(max=width)
    w = max(int(c.max()), 1) if trim else width
    j = torch.arange(w, device=idx.device)
    mask = j[None, :] < c[:, None]
    pos = torch.where(mask, st[k + "_off"][idx][:, None] + j[None, :], 0)
    return pos, mask, w


def _gather_col(st, col, pos, bsz, w):
    flat = st[col]
    if flat.numel() == 0:
        return torch.zeros((bsz, w) + tuple(flat.shape[1:]), dtype=flat.dtype, device=pos.device)
    return flat[pos]


def _tgather_store(st, col, k, idx, width, trim=False):
    pos, mask, w = _group_index(st, k, idx, width, trim=trim)
    return _gather_col(st, col, pos, len(idx), w), mask


def _pad_raw(raw):
    widths = {"ents": N_ENT, "em": N_ENT, "eids": N_ENT, "eridx": N_ENT, "ertyp": N_ENT,
              "acts": N_ACT, "am": N_ACT, "aids": N_ACT, "aent": N_ACT, "tgt": N_ACT, "act_q": N_ACT, "act_n": N_ACT,
              "pool": N_POOL, "pm": N_POOL, "ph": N_POOL}
    if "hid" in raw:
        widths.update({"hid": N_HID, "hm": N_HID, "hids": N_HID})
    if "oracle_act_q" in raw:
        widths["oracle_act_q"] = N_ACT
    out = dict(raw)
    for k, w in widths.items():
        v = raw[k]
        pad = w - v.shape[1]
        if pad > 0:
            fill = NO_ENT if k in ("eridx", "aent") else (float("nan") if k in ("act_q", "oracle_act_q") else 0)
            z = torch.full((v.shape[0], pad) + tuple(v.shape[2:]), fill, dtype=v.dtype, device=v.device)
            out[k] = torch.cat([v, z], 1)
    return out


def _batch_from_store(st, s, load_critic, idx, device, trim=None, max_e=None, max_a=None, feat_dtype=None):
    device = torch.device(device)
    # Default (`trim=None`): static bucket widths when `max_e`/`max_a` set or on CUDA (`0` GPU->CPU syncs, `0` recompiles)
    # and single-pass group trimming on CPU when `max_e`/`max_a` omitted.
    if trim is None:
        do_trim = (max_e is None and max_a is None and s.type != "cuda" and device.type != "cuda")
    else:
        do_trim = bool(trim)
    if isinstance(idx, torch.Tensor):
        i = idx.to(device=s, dtype=torch.long)
    else:
        i = torch.as_tensor(np.asarray(idx), dtype=torch.long, device=s)
    bsz = len(i)
    cap_e = N_ENT if max_e is None else int(max_e)
    cap_a = N_ACT if max_a is None else int(max_a)
    ent_pos, em, w_e = _group_index(st, "ent", i, cap_e, trim=do_trim)
    ents = _gather_col(st, "ents", ent_pos, bsz, w_e)
    eids = _gather_col(st, "ent_ids", ent_pos, bsz, w_e)
    eridx = _gather_col(st, "ent_rel_idx", ent_pos, bsz, w_e)
    ertyp = _gather_col(st, "ent_rel_type", ent_pos, bsz, w_e)

    act_pos, am, w_a = _group_index(st, "act", i, cap_a, trim=do_trim)
    acts = _gather_col(st, "acts", act_pos, bsz, w_a)
    aids = _gather_col(st, "act_ids", act_pos, bsz, w_a)
    aent = _gather_col(st, "act_ent_idx", act_pos, bsz, w_a)
    tgt = _gather_col(st, "target", act_pos, bsz, w_a)
    act_q = _gather_col(st, "act_q", act_pos, bsz, w_a)
    act_n = _gather_col(st, "act_n", act_pos, bsz, w_a)

    pool_pos, pm, w_p = _group_index(st, "pool", i, N_POOL, trim=do_trim)
    pool = _gather_col(st, "pool", pool_pos, bsz, w_p)
    ph = _gather_col(st, "pool_hand", pool_pos, bsz, w_p)

    raw = {
        "glob": st["glob"][i], "ents": ents, "em": em, "eids": eids, "eridx": eridx, "ertyp": ertyp,
        "acts": acts, "am": am, "aids": aids, "aent": aent, "tgt": tgt, "act_q": act_q, "act_n": act_n,
        "pool": pool, "pm": pm, "ph": ph,
        "chosen": st["chosen"][i], "logp": st["logp"][i], "z": st["z"][i], "z_td": st["z_td"][i],
        "qval": st["qval"][i], "turns_left": st["turns_left"][i],
        "final_life_diff": st["final_life_diff"][i], "next_life_delta": st["next_life_delta"][i], "next_board_delta": st["next_board_delta"][i],
        "lethal_2t": st["lethal_2t"][i], "next_mana_delta": st["next_mana_delta"][i],
        "outcome_margin": st["outcome_margin"][i], "opp_mana_board_jump": st["opp_mana_board_jump"][i],
        "belief_meta": st["belief_meta"][i], "val_w": st["val_w"][i],
        "game_val_w": st["game_val_w"][i] if "game_val_w" in st else st["val_w"][i],
        "run": st["run"][i],
    }
    if "oracle_v" in st:
        raw["oracle_v"] = st["oracle_v"][i]
    if "oracle_probs" in st:
        raw["oracle_probs"] = st["oracle_probs"][i]
    if "oracle_act_q" in st:
        raw["oracle_act_q"] = _gather_col(st, "oracle_act_q", act_pos, bsz, w_a)
    if load_critic:
        hid_pos, hm, w_h = _group_index(st, "hid", i, N_HID, trim=do_trim)
        hid = _gather_col(st, "hid", hid_pos, bsz, w_h)
        hids = _gather_col(st, "hid_ids", hid_pos, bsz, w_h)
        raw.update({"hid": hid, "hm": hm, "hids": hids})
    if device != s:
        raw = {k: v.to(device, non_blocking=v.is_pinned()) for k, v in raw.items()}
    f = torch.float32
    fd = f if feat_dtype is None else feat_dtype
    r = raw
    em, am, pm = r["em"], r["am"], r["pm"]
    em_rel = em.unsqueeze(-1) if r["eridx"].ndim == 3 else em
    u16_long = lambda x: (x.to(torch.int32) & 0xFFFF).long()
    tgt = torch.where(am, r["tgt"].to(f), 0)
    tgt = tgt / tgt.sum(1, keepdim=True).clamp(min=1e-6)
    out = {
        "glob": r["glob"].to(fd),
        "ents": r["ents"].to(fd) * em[..., None].to(fd),
        "ent_ids": u16_long(r["eids"]) * em,
        "ent_mask": em,
        "ent_rel_idx": torch.where(em_rel, r["eridx"].long(), NO_ENT),
        "ent_rel_type": torch.where(em_rel, r["ertyp"].long(), 0),
        "acts": r["acts"].to(fd) * am[..., None].to(fd),
        "act_ids": u16_long(r["aids"]) * am,
        "act_mask": am,
        "act_ent_idx": torch.where(am, r["aent"].long(), NO_ENT),
        "target": tgt,
        "act_q": torch.where(am, r["act_q"].to(f), torch.full_like(r["act_q"].to(f), float("nan"))),
        "act_n": r["act_n"].long() * am,
        "chosen": r["chosen"].clamp(max=max(am.shape[1] - 1, 0)),
        "logp": r["logp"].to(f),
        "pool": u16_long(r["pool"]) * pm,
        "pool_hand": r["ph"].to(f) * pm,
        "pool_mask": pm,
        "z": r["z"].to(f),
        "z_td": r["z_td"].to(f),
        "qval": r["qval"].to(f),
        "turns_left": r["turns_left"].to(f),
        "final_life_diff": r["final_life_diff"].to(f),
        "next_life_delta": r["next_life_delta"].to(f),
        "next_board_delta": r["next_board_delta"].to(f),
        "lethal_2t": r["lethal_2t"].to(f),
        "next_mana_delta": r["next_mana_delta"].to(f),
        "outcome_margin": r["outcome_margin"].to(f),
        "opp_mana_board_jump": r["opp_mana_board_jump"].to(f),
        "belief_meta": r["belief_meta"].to(f),
        "val_w": r["val_w"].to(f),
        "game_val_w": r["game_val_w"].to(f),
        "run": r["run"].long(),
    }
    if "oracle_v" in r:
        out["oracle_v"] = r["oracle_v"].to(f)
    if "oracle_probs" in r:
        out["oracle_probs"] = r["oracle_probs"].to(f)
    if "oracle_act_q" in r:
        oaq_f = r["oracle_act_q"].to(f)
        out["oracle_act_q"] = torch.where(am, oaq_f, torch.full_like(oaq_f, float("nan")))
    if load_critic:
        hm = r["hm"]
        out.update({
            "hid": r["hid"].to(fd) * hm[..., None].to(fd),
            "hid_ids": u16_long(r["hids"]) * hm,
            "hid_mask": hm,
        })
    return out


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("--compact", "--merge", dest="compact", nargs="+", help="merge fleet chunk shards in each dir into one merged.* shard")
    ap.add_argument("--repair-mixed-cpu", nargs="+", help="repair already-compacted merged.* shards with 4k CPU rows")
    ap.add_argument("--cardtext", default=None, help="optional 32k cardtext .npy path for 4k->32k harmonization")
    ap.add_argument("--keep-chunks", action="store_true")
    args = ap.parse_args()
    for d in args.compact or []:
        compact_dir(d, delete_chunks=not args.keep_chunks, cardtext_path=args.cardtext)
    for d in args.repair_mixed_cpu or []:
        repair_mixed_merged_shard(d, cardtext_path=args.cardtext)
