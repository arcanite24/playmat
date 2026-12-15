"""Supervised training (#390 Track B, L1 and L4, and the breakthrough loop):
the policy learns the recorded search policy, the value head learns each game's result (mixed with root search Q when
present, weighted by inverse-sqrt game length), the belief head learns opponent hand cards, and an optional
training-only auxiliary head predicts turns remaining and endgame life differential.

python train.py --data data/r1 --data data/r2 --out runs/r2 --bs 2048 --amp 1 --no-critic
"""

import argparse
from concurrent.futures import ThreadPoolExecutor
import copy
import hashlib
import json
import math
import os
import time

import numpy as np
import torch
import torch.nn.functional as F

from data import Data, N_HID, TRAIN_BUCKETS, compact_dir
from model import (
    AUX_OUT_DIM,
    ActQHead,
    AuxHead,
    BELIEF_META_F,
    BUCKETS,
    BUCKETS_32K,
    Critic,
    GLOB_F,
    NO_ENT,
    TXV2_PRESETS,
    TXV3_PRESETS,
    ThreatHead,
    Tx,
    TxV2,
    TxV3,
    build,
    export,
    hl_gauss_mean,
    hl_gauss_targets,
    load_dir,
    params,
    save_dir,
)


def oracle_batch(b, hid_drop_p=0.0, training=False):
    """Appends opponent hidden-hand tokens (`hid`, `hid_ids`, `hid_mask`) onto entity tokens for Perfect-Information
    Oracle Critic training/distillation (PerfectDou / Suphx style). Populates `hid[..., 47]` (`opp_can_cast_now`) from
    public opponent mana + hidden mana pips, and optionally applies stochastic hidden-hand masking (`hid_drop_p`) during
    Oracle training to prevent 30-step same-game `(my_deck, opp_hand) -> z` memorization."""
    if "hid" not in b or b["hid"].shape[1] == 0:
        return b
    out = dict(b)
    hid_f = b["hid"]
    hm = b["hid_mask"]
    hid_ids = b["hid_ids"]
    if hid_f.shape[-1] < b["ents"].shape[-1]:
        hid_f = F.pad(hid_f, (0, b["ents"].shape[-1] - hid_f.shape[-1]))
    elif hid_f.shape[-1] > b["ents"].shape[-1]:
        hid_f = hid_f[..., : b["ents"].shape[-1]]

    # Populate `hid_f[..., 47]` (`opp_can_cast_now`) from hidden mana pips (`49..55`), MV (`16`), and opponent mana (`glob`)
    glob = b["glob"]
    if hid_f.shape[-1] >= 55 and glob.shape[-1] >= 77:
        req_pips = torch.round(hid_f[..., 49:55].float() * 4.0)
        req_mv = torch.round(hid_f[..., 16].float() * 5.0)
        avail_col = torch.round(glob[:, 71:77].float() * 3.0)
        avail_tot = torch.round(glob[:, 27].float() * 5.0)
        if glob.shape[-1] > 112:
            avail_tot = avail_tot + torch.round(glob[:, 112].float() * 6.0)
        if glob.shape[-1] > 116:
            avail_tot = avail_tot + torch.round(glob[:, 116].float() * 5.0)
        is_land_h = hid_f[..., 11] > 0.5
        can_cast = (~is_land_h) & (req_mv <= avail_tot.unsqueeze(1) + 0.1) & (req_pips <= avail_col.unsqueeze(1) + 0.1).all(dim=-1) & hm
        hid_f = hid_f.clone()
        hid_f[..., 47] = can_cast.to(hid_f.dtype)

    if training and hid_drop_p > 0.0:
        keep_hm = hm & (torch.rand(hm.shape, device=hm.device) >= float(hid_drop_p))
        hid_f = hid_f * keep_hm.unsqueeze(-1).to(hid_f.dtype)
        hid_ids = hid_ids * keep_hm.to(hid_ids.dtype)
        hm = keep_hm

    # Pad `hid` so `T_tot = 1 + ents.shape[1] + hid.shape[1]` is ALWAYS a multiple of 16 (`48, 80, 128`),
    # unlocking Cutlass/cuDNN Fused Bias SDPA (`12 -> 16` pad when `N_HID=12`, zero shard changes!).
    cur_tot = 1 + b["ents"].shape[1] + hm.shape[1]
    rem16 = cur_tot % 16
    if rem16 != 0:
        pad_h = 16 - rem16
        hid_f = F.pad(hid_f, (0, 0, 0, pad_h))
        hid_ids = F.pad(hid_ids, (0, pad_h), value=0)
        hm = F.pad(hm, (0, pad_h), value=False)

    if b["ent_rel_idx"].ndim == 3:
        rk = b["ent_rel_idx"].shape[-1]
        pad_ri = torch.full(hid_ids.shape + (rk,), NO_ENT, dtype=b["ent_rel_idx"].dtype, device=b["ent_rel_idx"].device)
        pad_rt = torch.zeros(hid_ids.shape + (rk,), dtype=b["ent_rel_type"].dtype, device=b["ent_rel_type"].device)
    else:
        pad_ri = torch.full_like(hid_ids, NO_ENT)
        pad_rt = torch.zeros_like(hid_ids)
    out["ents"] = torch.cat([b["ents"], hid_f], dim=1)
    out["ent_ids"] = torch.cat([b["ent_ids"], hid_ids], dim=1)
    out["ent_mask"] = torch.cat([b["ent_mask"], hm], dim=1)
    out["ent_rel_idx"] = torch.cat([b["ent_rel_idx"], pad_ri], dim=1)
    out["ent_rel_type"] = torch.cat([b["ent_rel_type"], pad_rt], dim=1)
    return out


def device():
    if torch.backends.mps.is_available():
        return torch.device("mps")
    if torch.cuda.is_available():
        torch.backends.cuda.matmul.allow_tf32 = True
        torch.backends.cudnn.allow_tf32 = True
        return torch.device("cuda")
    return torch.device("cpu")


def tx_sizes(s):
    """`--tx` as JSON or as k=v pairs"""
    s = s.strip()
    if s.startswith("{"):
        return json.loads(s)
    out = {}
    for kv in s.split(","):
        if not kv:
            continue
        k, v = kv.split("=", 1)
        v = v.strip()
        try:
            out[k.strip()] = float(v) if "." in v else int(v)
        except ValueError:
            out[k.strip()] = v
    return out


def value_head_params(net):
    """Parameters belonging exclusively to the value head (for higher weight decay and refitting)."""
    if isinstance(net, (Tx, TxV2)) and net.val_mlp:
        mods = [net.val_ln, net.val_fc1, net.val_fc2]
        if hasattr(net, "val_ffn_ln"):
            mods.append(net.val_ffn_ln)
        if hasattr(net, "val_ffn"):
            mods.append(net.val_ffn)
    else:
        mods = [net.value]
    return [p for m in mods for p in m.parameters()]


def refit_value(net, critic, data, train_idx, test_idx, dev, bs, report, q_mix=0.0, oracle_net=None, oracle_mix=0.0, recency_decay=1.0, recency_half_life=0):
    """One pass over recent-weighted training decisions that fits only the value head on the frozen trunk."""
    if isinstance(net, (Tx, TxV2)) and net.val_mlp:
        for m in (net.val_ln, net.val_fc1, net.val_fc2):
            m.reset_parameters()
        if hasattr(net, "val_ffn_ln"):
            net.val_ffn_ln.reset_parameters()
        if hasattr(net, "val_ffn"):
            torch.nn.init.zeros_(net.val_ffn.w3.weight)
        head_params = value_head_params(net)
    else:
        net.value.reset_parameters()
        head_params = list(net.value.parameters())
    for p in net.parameters():
        p.requires_grad_(False)
    for p in head_params:
        p.requires_grad_(True)
    opt = torch.optim.AdamW(head_params, lr=5e-4, weight_decay=5e-2)
    rng = np.random.default_rng(1)
    blocks = _select_epoch_blocks(data, min(len(train_idx), 250_000), 0, rng, recency_decay=recency_decay, recency_half_life=recency_half_life)
    cand = np.concatenate([np.arange(s, min(s + 512, len(data))) for s in blocks]) if len(blocks) else train_idx
    cand = cand[((data.game[cand] // 2) % 10) != 0]
    perm = rng.permutation(cand)[:200_000]
    # Keep trunk & val_drop deterministic during frozen-trunk linear/MLP value refit
    net.eval()
    amp_rf = dev.type == "cuda"
    for i in range(0, len(perm), bs):
        b = data.batch(perm[i : i + bs], dev)
        with torch.autocast("cuda", dtype=torch.bfloat16, enabled=amp_rf):
            val = losses(
                net, None, None, b,
                q_mix=q_mix, val_prob=1.0, detach_val=True,
                oracle_net=oracle_net, oracle_mix=oracle_mix,
            )[1]
        opt.zero_grad(set_to_none=True)
        val.backward()
        opt.step()
    for p in net.parameters():
        p.requires_grad_(True)
    ev = evaluate(net, critic, data, test_idx, dev, q_mix=0.0)
    report["value_refit_logloss"] = ev["value_logloss"]
    print(f"TRAIN value head refit: held-out log loss {ev['value_logloss']:.4f}", flush=True)


def oracle_ckpt_fingerprint(oracle_dir):
    """Deterministic short fingerprint `or_<name>_<sha12>` for persistent per-round Oracle target caching."""
    h = hashlib.sha256()
    for fn in ("arch.json", "meta.json"):
        p = os.path.join(oracle_dir, fn)
        if os.path.exists(p):
            with open(p, "rb") as f:
                h.update(f.read())
    pt = os.path.join(oracle_dir, "net.pt")
    if not os.path.exists(pt):
        pt = os.path.join(oracle_dir, "model.pt")
    if os.path.exists(pt):
        sz = os.path.getsize(pt)
        h.update(str(sz).encode("ascii"))
        with open(pt, "rb") as f:
            h.update(f.read(65536))
            if sz > 131072:
                f.seek(sz - 65536)
                h.update(f.read(65536))
    base = os.path.basename(os.path.normpath(oracle_dir))
    return f"or_{base}_{h.hexdigest()[:12]}"


def precompute_oracle_targets(oracle_net, data, dev, bs=2048, active_mask=None, use_hid=True):
    """Computes frozen Oracle/Teacher value targets (both scalar mean AND full HL-Gauss K-bin distribution when K > 1)
    plus per-action Q predictions (`oracle_act_q`) across `data` (16-byte aligned buckets + frozen)."""
    t0 = time.time()
    oracle_net.eval()
    orig_or = getattr(oracle_net, "_orig_mod", oracle_net)
    emb_or = getattr(orig_or, "emb", None)
    if emb_or is not None and hasattr(emb_or, "freeze_for_inference") and callable(emb_or.freeze_for_inference):
        emb_or.freeze_for_inference()
    n = len(data)
    out_v = np.full(n, np.nan, dtype=np.float16)
    k_or = int(getattr(orig_or, "val_bins", 1))
    out_probs = np.full((n, k_or), np.nan, dtype=np.float16) if k_or > 1 else None
    has_or_aq = hasattr(orig_or, "forward_with_act_q")
    out_aq = np.full(len(data.act_q), np.nan, dtype=np.float16) if has_or_aq else None
    amp_or = dev.type == "cuda"
    elig = ((data.game // 2) % 10) != 0
    if active_mask is not None:
        elig = elig & np.asarray(active_mask, dtype=bool)
    active = np.nonzero(elig)[0]
    if len(active) == 0:
        return out_v, out_probs, out_aq
    tot_eh = data.n_ent[active].astype(np.int32) + (data.n_hid[active].astype(np.int32) if use_hid else 0)
    sort_key = tot_eh * 256 + data.n_act[active].astype(np.int32)
    order = active[np.argsort(sort_key, kind="mergesort")]
    n_act_tot = len(order)
    next_log = 1_000_000
    or_dt = torch.bfloat16 if amp_or else None
    with torch.inference_mode(), torch.autocast("cuda", dtype=torch.bfloat16, enabled=amp_or):
        for i in range(0, n_act_tot, bs):
            j = order[i : min(i + bs, n_act_tot)]
            max_eh = int((data.n_ent[j] + (data.n_hid[j] if use_hid else 0)).max())
            max_e_only = int(data.n_ent[j].max())
            max_na = int(data.n_act[j].max())
            # Align `T_tot` to `{32, 48, 64, 80, 112, 128}` (`% 16 == 0`) for Cutlass/cuDNN Fused Bias SDPA!
            b_eh = 31 if max_eh <= 31 else (63 if max_eh <= 63 else 111)
            b_e = 31 if max_e_only <= 31 else (63 if max_e_only <= 63 else 111)
            b_na = 16 if max_na <= 16 else 24
            if data.store is None:
                b = data.batch_np_oracle(j, dev, max_tot_e=(b_eh if use_hid else b_e), max_a=b_na, feat_dtype=or_dt)
            else:
                b = data.batch(j, dev, trim=False, max_e=b_e, max_a=b_na, feat_dtype=or_dt)
            ob = oracle_batch(b, hid_drop_p=0.0, training=False) if use_hid else b
            if has_or_aq:
                _, v_raw, _, aq_prob = oracle_net.forward_with_act_q(ob)
            else:
                _, v_raw, _ = oracle_net(ob)
                aq_prob = None
            if v_raw.ndim == 2:
                if out_probs is None:
                    out_probs = np.full((n, v_raw.shape[-1]), np.nan, dtype=np.float16)
                p_or = F.softmax(v_raw.float(), dim=-1)
                out_probs[j] = p_or.cpu().numpy().astype(np.float16)
            v_or = hl_gauss_mean(v_raw).clamp(0.01, 0.99)
            out_v[j] = v_or.float().cpu().numpy().astype(np.float16)
            if aq_prob is not None:
                aq_np = aq_prob.float().cpu().numpy().astype(np.float16)
                w_a = aq_np.shape[1]
                c_j = np.minimum(data.n_act[j], w_a)
                ar = np.arange(w_a, dtype=np.int64)[None, :]
                valid_m = ar < c_j[:, None]
                pos = data.act_off[j, None] + ar
                out_aq[pos[valid_m]] = aq_np[valid_m]
            done = i + len(j)
            if done >= next_log:
                dt = max(time.time() - t0, 1e-3)
                print(f"TRAIN oracle cache: {done}/{n_act_tot} ({100.0 * done / n_act_tot:.0f}%, {dt:.0f}s, {done / dt:.0f} dec/s)", flush=True)
                next_log += 1_000_000
    kind_s = f"{out_probs.shape[1]}-bin HL-Gauss" if out_probs is not None else "scalar"
    aq_s = "+act_q" if out_aq is not None else ""
    print(f"TRAIN cached {n_act_tot} frozen oracle targets ({kind_s}{aq_s}) in {time.time() - t0:.1f} s", flush=True)
    return out_v, out_probs, out_aq


def load_or_compute_oracle_targets(
    oracle_net,
    oracle_dir,
    data,
    round_dirs,
    dev,
    bs=2048,
    cache_dir=None,
    hf_cache_repo=None,
    hf_token=None,
    upload_cache=True,
    allow_subsampled=False,
    use_hid=True,
):
    """Per-round persistent Oracle/Teacher target cache (`<cache_dir>/<oracle_tag>/<round>.npz` + optional HF sync).
    Loads pre-cached historical rounds in seconds and computes ONLY uncached delta rounds."""
    if not cache_dir and not hf_cache_repo:
        return precompute_oracle_targets(oracle_net, data, dev, bs=bs, use_hid=use_hid)
    if not allow_subsampled and len(round_dirs) != data.num_dirs:
        return precompute_oracle_targets(oracle_net, data, dev, bs=bs, use_hid=use_hid)

    mode_suf = "" if use_hid else "_nohid"
    tag = oracle_ckpt_fingerprint(oracle_dir) + mode_suf
    root_cache = os.path.abspath(cache_dir or os.path.join(os.path.dirname(os.path.abspath(round_dirs[0])), "_oracle_cache"))
    tag_dir = os.path.join(root_cache, tag)
    os.makedirs(tag_dir, exist_ok=True)

    round_names = [os.path.basename(os.path.normpath(d)) for d in round_dirs]
    missing_r = [rn for rn in round_names if not os.path.exists(os.path.join(tag_dir, f"{rn}.npz"))]
    if missing_r and hf_cache_repo:
        try:
            from huggingface_hub import snapshot_download

            t_dl = time.time()
            snapshot_download(
                repo_id=hf_cache_repo,
                repo_type="dataset",
                local_dir=root_cache,
                allow_patterns=[f"oracle_cache/{tag}/{rn}.npz" for rn in missing_r],
                token=hf_token,
            )
            dl_sub = os.path.join(root_cache, "oracle_cache", tag)
            if os.path.isdir(dl_sub):
                for rn in missing_r:
                    src_f = os.path.join(dl_sub, f"{rn}.npz")
                    dst_f = os.path.join(tag_dir, f"{rn}.npz")
                    if os.path.exists(src_f) and not os.path.exists(dst_f):
                        os.replace(src_f, dst_f)
            print(f"TRAIN oracle HF cache pull ({tag}): checked {len(missing_r)} rounds in {time.time() - t_dl:.1f} s", flush=True)
        except Exception as e:
            print(f"TRAIN oracle HF cache pull skipped ({e})", flush=True)

    n = len(data)
    orig_or = getattr(oracle_net, "_orig_mod", oracle_net)
    k_or = int(getattr(orig_or, "val_bins", 1))
    has_or_aq = hasattr(orig_or, "forward_with_act_q")
    out_v = np.full(n, np.nan, dtype=np.float16)
    out_probs = np.full((n, k_or), np.nan, dtype=np.float16) if k_or > 1 else None
    out_aq = np.full(len(data.act_q), np.nan, dtype=np.float16) if has_or_aq else None

    uncached_mask = np.zeros(n, dtype=bool)
    uncached_r_indices = []
    loaded_rounds = 0
    t_ld = time.time()
    # Precompute contiguous row spans per `run` index (`Data` concatenates parts in non-decreasing `r` order)
    run_edges = np.searchsorted(data.run, np.arange(len(round_dirs) + 1))

    for r_idx, rn in enumerate(round_names):
        a0, a1 = int(run_edges[r_idx]), int(run_edges[r_idx + 1])
        n_r = a1 - a0
        if n_r <= 0:
            continue
        act0, act1 = int(data.act_off[a0]), int(data.act_off[a1])
        c_act_r = act1 - act0
        npz_f = os.path.join(tag_dir, f"{rn}.npz")
        ok = False
        if os.path.exists(npz_f):
            try:
                z = np.load(npz_f)
                if int(z["n_rows"]) == n_r and int(z["n_acts"]) == c_act_r:
                    out_v[a0:a1] = z["oracle_v"]
                    if out_probs is not None and "oracle_probs" in z and z["oracle_probs"].shape == (n_r, k_or):
                        out_probs[a0:a1] = z["oracle_probs"]
                    if out_aq is not None and "oracle_act_q" in z and len(z["oracle_act_q"]) == c_act_r:
                        out_aq[act0:act1] = z["oracle_act_q"]
                    ok = True
                    loaded_rounds += 1
            except Exception:
                ok = False
        if not ok:
            uncached_mask[a0:a1] = True
            uncached_r_indices.append(r_idx)

    if loaded_rounds > 0:
        print(f"TRAIN loaded persistent oracle cache ({tag}) for {loaded_rounds}/{len(round_names)} rounds in {time.time() - t_ld:.1f} s", flush=True)

    if uncached_r_indices:
        dv, dp, daq = precompute_oracle_targets(oracle_net, data, dev, bs=bs, active_mask=uncached_mask, use_hid=use_hid)
        out_v[uncached_mask] = dv[uncached_mask]
        if out_probs is not None and dp is not None:
            out_probs[uncached_mask] = dp[uncached_mask]
        for r_idx in uncached_r_indices:
            a0, a1 = int(run_edges[r_idx]), int(run_edges[r_idx + 1])
            act0, act1 = int(data.act_off[a0]), int(data.act_off[a1])
            if out_aq is not None and daq is not None:
                out_aq[act0:act1] = daq[act0:act1]
            rn = round_names[r_idx]
            tmp_f = os.path.join(tag_dir, f"_{rn}.tmp.npz")
            dst_f = os.path.join(tag_dir, f"{rn}.npz")
            save_kw = {
                "n_rows": np.int64(a1 - a0),
                "n_acts": np.int64(act1 - act0),
                "oracle_v": out_v[a0:a1],
            }
            if out_probs is not None:
                save_kw["oracle_probs"] = out_probs[a0:a1]
            if out_aq is not None:
                save_kw["oracle_act_q"] = out_aq[act0:act1]
            np.savez(tmp_f, **save_kw)
            os.replace(tmp_f, dst_f)

        if hf_cache_repo and upload_cache and hf_token:
            try:
                from huggingface_hub import HfApi

                api = HfApi(token=hf_token)
                allow_up = [f"{round_names[r]}.npz" for r in uncached_r_indices]
                api.upload_folder(
                    folder_path=tag_dir,
                    path_in_repo=f"oracle_cache/{tag}",
                    repo_id=hf_cache_repo,
                    repo_type="dataset",
                    allow_patterns=allow_up,
                    commit_message=f"Cache {len(allow_up)} Oracle target rounds ({tag})",
                )
                print(f"TRAIN uploaded {len(allow_up)} new oracle cache files -> {hf_cache_repo}/oracle_cache/{tag}", flush=True)
            except Exception as e:
                print(f"TRAIN oracle HF cache upload warning: {e}", flush=True)

    return out_v, out_probs, out_aq


@torch.no_grad()
def _zeropower_ns5(G, steps=5):
    """5-step Newton-Schulz polar orthogonalization for Muon (Keller Jordan, 2024). Supports 2D [M, N] or 3D [K, M, N]."""
    a, b, c = 3.4445, -4.7750, 2.0315
    X = G.bfloat16()
    transposed = X.size(-2) > X.size(-1)
    if transposed:
        X = X.transpose(-2, -1)
    norm = X.flatten(-2).norm(dim=-1, keepdim=True).unsqueeze(-1)
    X = X / (norm + 1e-7)
    for _ in range(steps):
        A = X @ X.transpose(-2, -1)
        B = b * A + c * (A @ A)
        X = a * X + B @ X
    if transposed:
        X = X.transpose(-2, -1)
    return X.to(G.dtype)


class MuonHybrid(torch.optim.Optimizer):
    """Muon (Newton-Schulz orthogonalized momentum) on 2D hidden Transformer matrices + AdamW on all other params."""

    def __init__(self, param_groups, momentum=0.95, betas=(0.9, 0.999), eps=1e-8, chunk_map=None):
        defaults = dict(lr=1e-3, weight_decay=1e-4, momentum=momentum, betas=betas, eps=eps, is_muon=False)
        super().__init__(param_groups, defaults)
        self.chunk_map = chunk_map or {}

    @torch.no_grad()
    def step(self, closure=None):
        loss = closure() if closure is not None else None
        for group in self.param_groups:
            lr = group["lr"]
            wd = group["weight_decay"]
            if group.get("is_muon", False):
                mom = group["momentum"]
                for p in group["params"]:
                    if p.grad is None:
                        continue
                    g = p.grad
                    st = self.state[p]
                    if "buf" not in st:
                        st["buf"] = torch.zeros_like(g)
                    buf = st["buf"]
                    buf.mul_(mom).add_(g)
                    u = g.add(buf, alpha=mom)  # Nesterov momentum
                    k_chunks = self.chunk_map.get(id(p), 1)
                    if k_chunks > 1 and u.ndim == 2 and u.size(0) % k_chunks == 0:
                        sub_h = u.size(0) // k_chunks
                        orth = _zeropower_ns5(u.view(k_chunks, sub_h, u.size(1))).reshape_as(u)
                        scale = max(1.0, sub_h / p.size(1)) ** 0.5
                    else:
                        orth = _zeropower_ns5(u)
                        scale = max(1.0, p.size(0) / p.size(1)) ** 0.5
                    if wd > 0:
                        p.mul_(1.0 - lr * wd)
                    p.add_(orth, alpha=-lr * scale)
            else:
                b1, b2 = group["betas"]
                eps = group["eps"]
                # Group active AdamW tensors by `(device, dtype, step)` for fused `torch._foreach_*` updates
                buckets = {}
                for p in group["params"]:
                    if p.grad is None:
                        continue
                    st = self.state[p]
                    if "step" not in st:
                        st["step"] = 0
                        st["m"] = torch.zeros_like(p.grad)
                        st["v"] = torch.zeros_like(p.grad)
                    st["step"] += 1
                    key = (p.device, p.dtype, st["step"])
                    buckets.setdefault(key, ([], [], [], []) )
                    ps, gs, ms, vs = buckets[key]
                    ps.append(p)
                    gs.append(p.grad)
                    ms.append(st["m"])
                    vs.append(st["v"])
                for (_, _, step_i), (ps, gs, ms, vs) in buckets.items():
                    bc1 = 1.0 - b1 ** step_i
                    bc2 = 1.0 - b2 ** step_i
                    torch._foreach_lerp_(ms, gs, 1.0 - b1)
                    torch._foreach_mul_(vs, b2)
                    torch._foreach_addcmul_(vs, gs, gs, value=1.0 - b2)
                    if wd > 0:
                        torch._foreach_mul_(ps, 1.0 - lr * wd)
                    denom = torch._foreach_sqrt(vs)
                    torch._foreach_div_(denom, math.sqrt(bc2))
                    torch._foreach_add_(denom, eps)
                    torch._foreach_addcdiv_(ps, ms, denom, value=-lr / bc1)
        return loss


def losses(
    net,
    critic,
    aux_head,
    b,
    q_mix=0.0,
    pol_min_run=0,
    pol_old_weight=0.0,
    val_prob=1.0,
    detach_val=False,
    detach_aux=False,
    oracle_net=None,
    oracle_mix=0.0,
    oracle_mode=False,
    oracle_hid_drop=0.0,
    act_q_head=None,
    act_q_weight=0.0,
    pruned_q_margin=0.03,
    pruned_q_weight=0.10,
    opt_pol_weight=0.0,
    opt_ws_ema=None,
    threat_head=None,
    threat_weight=0.0,
    belief_count_weight=0.0,
    proj_text=None,
):
    raw_net = getattr(net, "_orig_mod", net)
    want_aux = aux_head is not None
    has_net_threat = getattr(raw_net, "threat", None) is not None
    has_net_aq = getattr(raw_net, "act_q_head", None) is not None
    want_ext_threat = (not has_net_threat) and (threat_head is not None) and (threat_weight > 0.0)
    want_vfeat = want_aux or want_ext_threat
    want_aq = (has_net_aq or act_q_head is not None) and act_q_weight > 0.0
    want_threat = (has_net_threat or threat_head is not None) and threat_weight > 0.0
    nb_in = oracle_batch(b, hid_drop_p=oracle_hid_drop, training=net.training) if oracle_mode else b
    emb_mod = getattr(raw_net, "emb", None)
    drop_salt = b.get("_drop_salt")
    if drop_salt is None and net.training and emb_mod is not None and not getattr(emb_mod, "_frozen", False) and getattr(emb_mod, "text", None) is not None and getattr(emb_mod, "id_drop", 0.0) > 0.0:
        drop_salt = emb_mod.sample_salt(b["glob"].device)
        nb_in = {**nb_in, "_drop_salt": drop_salt}
    aq_pred_builtin = None
    bl_compiled = None
    th_compiled = None
    if isinstance(raw_net, TxV2) and has_net_aq and has_net_threat:
        logits, v, h, vfeat, act_emb, aq_pred_builtin, bl_compiled, th_compiled = net(
            nb_in, detach_val=detach_val, proj_text=proj_text, return_train_heads=True
        )
    elif want_aq and has_net_aq:
        logits, v, h, vfeat, act_emb, aq_pred_builtin = net(nb_in, return_act_q_logits=True, detach_val=detach_val, proj_text=proj_text)
    elif want_aq:
        logits, v, h, vfeat, act_emb = net(nb_in, return_vfeat=True, return_act_emb=True, detach_val=detach_val)
    elif want_vfeat:
        logits, v, h, vfeat = net(nb_in, return_vfeat=True, detach_val=detach_val)
        act_emb = None
    else:
        logits, v, h = net(nb_in, detach_val=detach_val)
        vfeat, act_emb = None, None

    sw = b.get("_sample_w")
    logp = F.log_softmax(logits.float(), -1)
    pol_per = -(b["target"] * logp).sum(-1)
    if pol_min_run > 0:
        if pol_old_weight > 0.0:
            pm = torch.where(b["run"] >= pol_min_run, 1.0, float(pol_old_weight))
        else:
            pm = (b["run"] >= pol_min_run).float()
        if sw is not None:
            pm = pm * sw
        pol = (pol_per * pm).sum() / pm.sum().clamp(min=1.0)
    elif sw is not None:
        pol = (pol_per * sw).sum() / sw.sum().clamp(min=1.0)
    else:
        pol = pol_per.mean()

    # Empirical TD/MCTS target in [0, 1] + optional live or pre-cached Oracle value & per-action Q distillation
    z_emp = b["z_td"]
    if q_mix > 0.0:
        qv = b["qval"]
        has_q = torch.isfinite(qv)
        qv_safe = torch.nan_to_num(qv, nan=0.5).clamp(0.0, 1.0)
        z_emp = torch.where(has_q, (1.0 - q_mix) * z_emp + q_mix * qv_safe, z_emp)

    live_or_probs = None
    live_or_v = None
    live_or_aq = None
    if oracle_mix > 0.0 and "oracle_v" not in b and "oracle_probs" not in b and oracle_net is not None:
        with torch.no_grad():
            ob_live = oracle_batch(b, hid_drop_p=0.0, training=False)
            if hasattr(oracle_net, "forward_with_act_q"):
                _, v_or_raw, _, live_or_aq = oracle_net.forward_with_act_q(ob_live)
            else:
                _, v_or_raw, _ = oracle_net(ob_live)
            if v_or_raw.ndim == 2:
                live_or_probs = F.softmax(v_or_raw.float(), dim=-1)
            live_or_v = hl_gauss_mean(v_or_raw).clamp(0.01, 0.99)

    if v.ndim == 2:
        k_bins = v.shape[-1]
        p_emp = hl_gauss_targets(z_emp, n_bins=k_bins, sigma_ratio=0.75)
        or_p = b.get("oracle_probs") if "oracle_probs" in b else live_or_probs
        if oracle_mix > 0.0 and or_p is not None and or_p.shape[-1] == k_bins:
            or_p_f = torch.nan_to_num(or_p.float(), nan=1.0 / k_bins).clamp(min=0.0)
            or_p_f = or_p_f / or_p_f.sum(dim=-1, keepdim=True).clamp(min=1e-8)
            valid_op = torch.isfinite(or_p).all(dim=-1, keepdim=True)
            p_tgt = torch.where(valid_op, (1.0 - oracle_mix) * p_emp + oracle_mix * or_p_f, p_emp)
        elif oracle_mix > 0.0 and ("oracle_v" in b or live_or_v is not None):
            ov = b["oracle_v"] if "oracle_v" in b else live_or_v
            ov_safe = torch.nan_to_num(ov.float(), nan=0.5).clamp(0.01, 0.99)
            z_mix = torch.where(torch.isfinite(ov), (1.0 - oracle_mix) * z_emp + oracle_mix * ov_safe, z_emp)
            p_tgt = hl_gauss_targets(z_mix, n_bins=k_bins, sigma_ratio=0.75)
        else:
            p_tgt = p_emp
        val_per = -(p_tgt * F.log_softmax(v.float(), dim=-1)).sum(-1)
    else:
        z_tgt = z_emp
        if oracle_mix > 0.0 and ("oracle_v" in b or live_or_v is not None):
            ov = b["oracle_v"] if "oracle_v" in b else live_or_v
            ov_safe = torch.nan_to_num(ov.float(), nan=0.5).clamp(0.01, 0.99)
            z_tgt = torch.where(torch.isfinite(ov), (1.0 - oracle_mix) * z_tgt + oracle_mix * ov_safe, z_tgt)
        val_per = F.binary_cross_entropy_with_logits(v, z_tgt, reduction="none")

    if opt_pol_weight > 0.0 and "qval" in b:
        qv_o = b["qval"]
        has_qo = torch.isfinite(qv_o)
        v_est = hl_gauss_mean(v.detach())
        adv = (torch.nan_to_num(qv_o, nan=0.5).clamp(0.0, 1.0) - v_est).clamp(min=0.0)
        w_opt = torch.where(has_qo, adv * adv, torch.zeros_like(adv))
        if pol_min_run > 0:
            w_opt = w_opt * (b["run"] >= pol_min_run).float()
        if sw is not None:
            w_opt = w_opt * sw
            mean_w = w_opt.sum() / sw.sum().clamp(min=1.0)
            num_opt = (pol_per * w_opt).sum() / sw.sum().clamp(min=1.0)
        else:
            mean_w = w_opt.mean()
            num_opt = (pol_per * w_opt).mean()
        if opt_ws_ema is not None:
            opt_ws_ema.lerp_(mean_w.detach().float(), 0.05)
            denom = torch.maximum(opt_ws_ema, mean_w.detach().float()).clamp(min=1e-4)
        else:
            denom = mean_w.detach().float().clamp(min=1e-4)
        pol = pol + float(opt_pol_weight) * (num_opt / denom)

    vw = b["val_w"]
    if sw is not None:
        vw = vw * sw
    if val_prob < 1.0 and net.training:
        vm = (torch.rand_like(vw) < val_prob).float()
        vw = vw * vm
    val = (val_per * vw).sum() / vw.sum().clamp(min=1e-6)

    bl = bl_compiled if bl_compiled is not None else raw_net.belief_logits(h, b["pool"], drop_salt=drop_salt, proj_text=proj_text)
    m = b["pool_mask"].float()
    m_bel = (m * sw.unsqueeze(-1)) if sw is not None else m
    bel = (F.binary_cross_entropy_with_logits(bl, b["pool_hand"], reduction="none") * m_bel).sum() / m_bel.sum().clamp(min=1.0)
    if belief_count_weight > 0.0:
        pred_cnt = (torch.sigmoid(bl.float()) * m).sum(dim=-1)
        true_cnt = (b["pool_hand"].float() * m).sum(dim=-1)
        has_pool = (m.sum(dim=-1) > 0.5).float()
        if sw is not None:
            has_pool = has_pool * sw
        cnt_loss = (F.smooth_l1_loss(pred_cnt, true_cnt, reduction="none") * has_pool).sum() / has_pool.sum().clamp(min=1.0)
        bel = bel + float(belief_count_weight) * cnt_loss

    crit = F.binary_cross_entropy_with_logits(critic(b), b["z"]) if critic is not None else torch.zeros((), device=v.device)
    if want_aux:
        aux_pred = aux_head(vfeat.detach() if detach_val else vfeat)
        aux_cols = [b["turns_left"], b["final_life_diff"], b["next_life_delta"], b["next_board_delta"]]
        if aux_pred.shape[-1] >= 8 and "lethal_2t" in b:
            aux_cols += [b["lethal_2t"], b["next_mana_delta"], b["outcome_margin"], b["opp_mana_board_jump"]]
        aux_tgt = torch.stack(aux_cols[: aux_pred.shape[-1]], -1)
        aux_per = F.smooth_l1_loss(aux_pred, aux_tgt, reduction="none").mean(-1)
        aux = (aux_per * vw).sum() / vw.sum().clamp(min=1e-6)
    else:
        aux = torch.zeros((), device=v.device)

    if want_aq and "act_q" in b and b["act_q"].shape[1] > 0:
        aq = b["act_q"]
        am_b = b["act_mask"]
        has_emp_aq = torch.isfinite(aq) & am_b
        aq_emp_safe = torch.nan_to_num(aq, nan=0.5).clamp(0.0, 1.0)
        # Weight visited actions by `act_n / (act_n + 4.0)` when `act_n` was recorded (> 0), else 1.0
        if "act_n" in b:
            an_f = b["act_n"].float()
            vis_w = torch.where(an_f > 0.0, an_f / (an_f + 4.0), torch.ones_like(aq_emp_safe))
        else:
            vis_w = torch.ones_like(aq_emp_safe)
        oaq = b.get("oracle_act_q") if "oracle_act_q" in b else live_or_aq
        if oracle_mix > 0.0 and oaq is not None and oaq.shape == aq.shape:
            has_or_aq = torch.isfinite(oaq) & am_b
            oaq_safe = torch.nan_to_num(oaq.float(), nan=0.5).clamp(0.01, 0.99)
            # Strictly visited-only Oracle Q blend: NEVER supervise unvisited `act_n==0` moves with biased `oracle_act_q`!
            aq_tgt = torch.where(
                has_emp_aq & has_or_aq,
                (1.0 - oracle_mix) * aq_emp_safe + oracle_mix * oaq_safe,
                aq_emp_safe,
            )
        else:
            aq_tgt = aq_emp_safe
        aq_w = torch.where(has_emp_aq, vis_w, torch.zeros_like(aq_tgt))
        if sw is not None:
            aq_w = aq_w * sw.unsqueeze(-1)
        aq_pred = aq_pred_builtin if has_net_aq else act_q_head(act_emb)
        aq_loss = (F.binary_cross_entropy_with_logits(aq_pred.float(), aq_tgt.float(), reduction="none") * aq_w).sum() / aq_w.sum().clamp(min=1.0)

        # Soft pruned-action ranking margin: keep unvisited legal moves at least `pruned_q_margin` below worst visited Q
        if pruned_q_weight > 0.0:
            row_has_vis = has_emp_aq.any(dim=-1, keepdim=True)
            unvis_m = (am_b & (~has_emp_aq) & row_has_vis).float()
            if sw is not None:
                unvis_m = unvis_m * sw.unsqueeze(-1)
            q_min_vis = torch.where(has_emp_aq, aq_emp_safe, torch.full_like(aq_emp_safe, 2.0)).min(dim=-1, keepdim=True).values.detach()
            q_prob = torch.sigmoid(aq_pred.float())
            excess = F.relu(q_prob - (q_min_vis - float(pruned_q_margin)))
            pr_loss = ((excess * excess) * unvis_m).sum() / unvis_m.sum().clamp(min=1.0)
            aq_loss = aq_loss + float(pruned_q_weight) * pr_loss
    else:
        aq_loss = torch.zeros((), device=v.device)

    if want_threat and "belief_meta" in b:
        th_pred = th_compiled if th_compiled is not None else (raw_net.threat(h) if has_net_threat else threat_head(vfeat.detach() if detach_aux else vfeat))
        th_d = th_pred.shape[-1]
        bm = b["belief_meta"][..., :th_d]
        if bm.shape[-1] < th_d:
            bm = F.pad(bm, (0, th_d - bm.shape[-1]), value=float("nan"))
        bm_m = torch.isfinite(bm).float()
        if sw is not None:
            bm_m = bm_m * sw.unsqueeze(-1)
        bm_safe = torch.nan_to_num(bm, nan=0.0).clamp(0.0, 1.0)
        th_loss = (F.binary_cross_entropy_with_logits(th_pred.float(), bm_safe.float(), reduction="none") * bm_m).sum() / bm_m.sum().clamp(min=1.0)
    else:
        th_loss = torch.zeros((), device=v.device)

    right = (logits.argmax(-1) == b["target"].argmax(-1)).float()
    off = (b["target"].argmax(-1) != 0).float()
    if sw is not None:
        acc = (right * sw).sum() / sw.sum().clamp(min=1.0)
        acc_off = (right * off * sw).sum() / (off * sw).sum().clamp(min=1.0)
        quick_rate = 1.0 - (off * sw).sum() / sw.sum().clamp(min=1.0)
    else:
        acc = right.mean()
        acc_off = (right * off).sum() / off.sum().clamp(min=1.0)
        quick_rate = 1 - off.mean()
    return pol, val, bel, crit, aux, acc, acc_off, quick_rate, aq_loss, th_loss


def evaluate(net, critic, data, idx, dev, bs=2048, q_mix=0.0, pol_min_run=0, oracle_mode=False, max_eval=150_000):
    raw_ev = getattr(net, "_orig_mod", net)
    net.eval()
    acc_dt = torch.float32 if dev.type == "mps" else torch.float64
    tot_gpu = torch.zeros(15, device=dev, dtype=acc_dt)
    n = len(idx)
    if n == 0:
        net.train()
        return {
            "policy_ce": 0.0, "value_logloss": 0.0, "step_value_logloss": 0.0, "belief_logloss": 0.0,
            "critic_logloss": 0.0, "accuracy": 0.0, "accuracy_not_quick": 0.0, "teacher_picks_quick": 0.0,
        }
    if n > max_eval:
        step = max(n // max_eval, 1)
        idx = idx[::step]
        n = len(idx)
    amp_ev = dev.type == "cuda"
    ev_dt = torch.bfloat16 if amp_ev else None

    # Sort into the 3 aligned `(31,16), (63,24), (111,24)` buckets (`T % 16 == 0`) for 3x faster Cutlass SDPA eval!
    ne_ev = data.n_ent[idx]
    na_ev = data.n_act[idx]
    m0 = (ne_ev <= TRAIN_BUCKETS[0][0]) & (na_ev <= TRAIN_BUCKETS[0][1])
    m1 = (~m0) & (ne_ev <= TRAIN_BUCKETS[1][0])
    m2 = (~m0) & (~m1)
    ev_groups = [
        (TRAIN_BUCKETS[0][0], TRAIN_BUCKETS[0][1], idx[m0]),
        (TRAIN_BUCKETS[1][0], TRAIN_BUCKETS[1][1], idx[m1]),
        (TRAIN_BUCKETS[2][0], TRAIN_BUCKETS[2][1], idx[m2]),
    ]

    with torch.no_grad(), torch.autocast("cuda", dtype=torch.bfloat16, enabled=amp_ev):
        emb_ev = getattr(raw_ev, "emb", None)
        proj_ev = (
            emb_ev.projected_text()
            if (emb_ev is not None and hasattr(emb_ev, "projected_text") and not getattr(emb_ev, "_frozen", True) and getattr(emb_ev, "text", None) is not None)
            else None
        )
        for max_e, max_a, g_idx in ev_groups:
            if len(g_idx) == 0:
                continue
            eff_bs = bs // 2 if (amp_ev and max_e >= 111 and bs >= 2048) else bs
            for i in range(0, len(g_idx), eff_bs):
                j = g_idx[i : i + eff_bs]
                wj = float(len(j))
                b = data.batch(j, dev, trim=False, max_e=max_e, max_a=max_a, feat_dtype=ev_dt)
                nb_in = oracle_batch(b) if oracle_mode else b
                if isinstance(raw_ev, TxV2):
                    logits, v, h = raw_ev(nb_in, proj_text=proj_ev)
                    bl = raw_ev.belief_logits(h, b["pool"], proj_text=proj_ev)
                else:
                    logits, v, h = raw_ev(nb_in)
                    bl = raw_ev.belief_logits(h, b["pool"])
                logp = F.log_softmax(logits.float(), -1)
                pol_per = -(b["target"] * logp).sum(-1)
                right = (logits.argmax(-1) == b["target"].argmax(-1)).float()
                off = (b["target"].argmax(-1) != 0).float()
                if pol_min_run > 0:
                    pm = (b["run"] >= pol_min_run).float()
                    tot_gpu[7] += (pol_per * pm).sum().to(acc_dt)
                    tot_gpu[8] += (right * off * pm).sum().to(acc_dt)
                    tot_gpu[9] += (off * pm).sum().to(acc_dt)
                    tot_gpu[10] += pm.sum().to(acc_dt)
                    pol = (pol_per * pm).sum() / pm.sum().clamp(min=1)
                else:
                    pol = pol_per.mean()
                if v.ndim == 2:
                    v_mu = hl_gauss_mean(v).clamp(1e-6, 1.0 - 1e-6)
                    with torch.amp.autocast("cuda", enabled=False):
                        val_per = F.binary_cross_entropy(v_mu.float().clamp(1e-6, 1.0 - 1e-6), b["z"].float(), reduction="none")
                else:
                    val_per = F.binary_cross_entropy_with_logits(v.float(), b["z"].float(), reduction="none")
                val_step = val_per.mean()
                gvw = b.get("game_val_w")
                if gvw is not None:
                    tot_gpu[11] += (val_per * gvw.float()).sum().to(acc_dt)
                    tot_gpu[12] += gvw.float().sum().to(acc_dt)
                m = b["pool_mask"].float()
                bel = (F.binary_cross_entropy_with_logits(bl.float(), b["pool_hand"].float(), reduction="none") * m).sum() / m.sum().clamp(min=1)
                crit = F.binary_cross_entropy_with_logits(critic(b), b["z"]) if critic is not None else torch.zeros((), device=v.device)
                acc = right.mean()
                acc_off = (right * off).sum() / off.sum().clamp(min=1)
                quick = 1.0 - off.mean()
                tot_gpu[13] += (right * off).sum().to(acc_dt)
                tot_gpu[14] += off.sum().to(acc_dt)
                batch_vec = torch.stack([pol.float(), val_step.float(), bel.float(), crit.float(), acc.float(), acc_off.float(), quick.float()]).to(acc_dt)
                tot_gpu[:7] += batch_vec * wj

    net.train()
    tot_np = tot_gpu.cpu().numpy()
    pol, val_step, bel, crit, acc, acc_off_legacy, quick = (tot_np[:7] / max(n, 1)).tolist()
    rec_pol_sum, rec_right_nq, rec_off_sum, rec_n, gval_sum, gval_w, all_right_nq, all_off_sum = tot_np[7:].tolist()
    acc_off = (all_right_nq / all_off_sum) if all_off_sum > 0 else acc_off_legacy
    val_game = (gval_sum / gval_w) if gval_w > 0 else val_step
    res = {
        "policy_ce": (rec_pol_sum / rec_n) if (pol_min_run > 0 and rec_n > 0) else pol,
        "value_logloss": val_game,
        "step_value_logloss": val_step,
        "belief_logloss": bel,
        "critic_logloss": crit,
        "accuracy": acc,
        "accuracy_not_quick": acc_off,
        "teacher_picks_quick": quick,
    }
    if pol_min_run > 0 and rec_off_sum > 0:
        res["recent_acc_nq"] = rec_right_nq / rec_off_sum
    return res


def _select_epoch_blocks(data, samples_target, pol_min_run, rng, block_len=512, recency_decay=0.92, recency_half_life=0, recent_repeat=1, legacy_control=False):
    """Picks block start indices totaling ~`samples_target` decisions.
    Older blocks are always sampled strictly WITHOUT replacement (<= 1.0x/epoch pass cap) using cumulative-decision-age
    exponential weighting; when `recent_repeat > 1` and `pol_min_run > 0`, recent (`run >= pol_min_run`) blocks are
    oversampled `recent_repeat` times per epoch so newly generated Obs-v5 / 32k rounds carry strong gradient weight."""
    n_total = len(data)
    n_blocks = max(1, (n_total + block_len - 1) // block_len)
    want_blocks = max(1, min(n_blocks, (samples_target + block_len - 1) // block_len))
    starts = np.arange(0, n_total, block_len)

    if recent_repeat > 1 and pol_min_run > 0:
        is_rec = data.run[starts] >= pol_min_run
        rec_starts = starts[is_rec]
        old_starts = starts[~is_rec]
        if len(rec_starts) > 0:
            rec_rep = np.repeat(rec_starts, int(recent_repeat))
            if not legacy_control and len(rec_rep) >= want_blocks:
                # A repeat budget that crowds out the latest data would silently clip
                # the newest rows. In that case prioritize a single pass, then history.
                rec_rep = rec_starts
                if len(rec_rep) > want_blocks:
                    rec_rep = rng.choice(rec_rep, size=want_blocks, replace=False)
            need_old = max(0, want_blocks - len(rec_rep))
            if need_old == 0 or len(old_starts) == 0:
                chosen = rec_rep[:want_blocks]
            elif need_old >= len(old_starts):
                chosen = np.concatenate([old_starts, rec_rep])
            else:
                centers = np.minimum(old_starts + block_len * 0.5, float(n_total))
                decisions_newer = np.maximum(0.0, float(n_total) - centers)
                if recency_half_life > 0:
                    w = np.power(0.5, decisions_newer / float(recency_half_life))
                elif 0.0 < recency_decay < 1.0:
                    w = np.power(recency_decay, decisions_newer / 100_000.0)
                else:
                    w = np.ones(len(old_starts), dtype=np.float64)
                w = w / w.sum()
                pick_old = rng.choice(old_starts, size=need_old, replace=False, p=w)
                chosen = np.concatenate([pick_old, rec_rep])
            chosen.sort()
            return chosen

    if want_blocks >= len(starts):
        return starts
    centers = np.minimum(starts + block_len * 0.5, float(n_total))
    decisions_newer = np.maximum(0.0, float(n_total) - centers)
    if recency_half_life > 0:
        w = np.power(0.5, decisions_newer / float(recency_half_life))
    elif 0.0 < recency_decay < 1.0:
        # Decay per 100k decisions (~1 nominal self-play generation) rather than raw --data CLI directory index
        w = np.power(recency_decay, decisions_newer / 100_000.0)
    else:
        w = np.ones(len(starts), dtype=np.float64)
    w = w / w.sum()
    chosen = rng.choice(starts, size=want_blocks, replace=False, p=w)
    chosen.sort()
    return chosen


def _bucket_step_schedule(bs_target, grad_accum_arg, dev, oracle_mode=False, heavy_arch=False):
    """Returns `[(max_e, max_a, m_bs, accum), ...]` for the 3 aligned `(E, A)` buckets (`T = 1 + E in (32, 64, 112)`).
    On <= 24 GB GPUs (e.g. L4), `--oracle-mode` (`T in 48, 80, 128`) or `d >= 640` / `layers >= 18` uses `(2, 4, 4)`
    micro-batching so `oracle-txv3-92m` runs comfortably at `grad_ckpt=2` (< 13 GB VRAM) without OOM."""
    is_cuda = dev if isinstance(dev, bool) else (getattr(dev, "type", "") == "cuda")
    small_vram = False
    vram_16g = False
    if not isinstance(dev, bool) and is_cuda and torch.cuda.is_available():
        idx_d = dev.index if dev.index is not None else torch.cuda.current_device()
        tot_mem = torch.cuda.get_device_properties(idx_d).total_memory
        small_vram = (tot_mem < 30 * (2**30))
        vram_16g = (tot_mem < 18 * (2**30))
    elif isinstance(dev, bool) and dev and (oracle_mode or heavy_arch):
        small_vram = True
    out = []
    for b_id, (max_e, max_a) in enumerate(TRAIN_BUCKETS):
        if grad_accum_arg > 0:
            accum = int(grad_accum_arg)
            m_bs = max(1, int(bs_target) // accum)
        elif int(bs_target) >= 2048 and is_cuda:
            if vram_16g or (small_vram and (oracle_mode or heavy_arch)):
                accum = (2, 4, 4)[b_id]
            else:
                accum = (1, 2, 4)[b_id]
            m_bs = max(1, int(bs_target) // accum)
        else:
            accum = 1
            m_bs = max(1, int(bs_target))
        out.append((max_e, max_a, m_bs, accum))
    return out


def _build_interleaved_bucket_steps_gpu(
    st, idx_gpu, bs_target, grad_accum_arg, dev, rng, compiled_cuda, oracle_mode=False, heavy_arch=False
):
    """Partitions `idx_gpu` on GPU into `(31,16), (63,24), (111,24)` buckets (`1` host count read per `512k` chunk),
    permutes within each bucket, wraps/pads remainders so `compiled_cuda` hits strictly 3 static shapes, and
    uniformly shuffles the step list across all buckets for zero intra-epoch distribution drift."""
    ne = st["n_ent"][idx_gpu]
    na = st["n_act"][idx_gpu]
    m0 = (ne <= TRAIN_BUCKETS[0][0]) & (na <= TRAIN_BUCKETS[0][1])
    m1 = (~m0) & (ne <= TRAIN_BUCKETS[1][0])
    m2 = (~m0) & (~m1)
    sched = _bucket_step_schedule(bs_target, grad_accum_arg, dev, oracle_mode=oracle_mode, heavy_arch=heavy_arch)
    steps = []
    for b_id, bm in enumerate((m0, m1, m2)):
        b_idx = idx_gpu[bm]
        n_b = int(b_idx.numel())
        if n_b == 0:
            continue
        max_e, max_a, m_bs, accum = sched[b_id]
        step_bs = m_bs * accum
        b_perm = b_idx[torch.randperm(n_b, device=b_idx.device)]
        if n_b >= step_bs:
            rem = n_b % step_bs
            if rem > 0 and compiled_cuda:
                need = step_bs - rem
                wrap_pos = torch.randint(0, n_b, (need,), device=b_idx.device)
                b_perm = torch.cat([b_perm, b_perm[wrap_pos]], dim=0)
            tot = int(b_perm.numel())
            for s in range(0, tot, step_bs):
                sl = b_perm[s : min(s + step_bs, tot)]
                steps.append((max_e, max_a, m_bs, sl, int(sl.numel())))
        else:
            if compiled_cuda:
                k_micro = max(1, math.ceil(n_b / m_bs))
                pad_tot = k_micro * m_bs
                if pad_tot > n_b:
                    pad_idx = b_perm[:1].expand(pad_tot - n_b)
                    b_perm = torch.cat([b_perm, pad_idx], dim=0)
                steps.append((max_e, max_a, m_bs, b_perm, n_b))
            else:
                steps.append((max_e, max_a, min(m_bs, n_b), b_perm, n_b))
    rng.shuffle(steps)
    return steps


def _build_interleaved_bucket_steps_cpu(
    data, idx_np, bs_target, grad_accum_arg, dev, rng, compiled_cuda, oracle_mode=False, heavy_arch=False
):
    ne = data.n_ent[idx_np]
    na = data.n_act[idx_np]
    m0 = (ne <= TRAIN_BUCKETS[0][0]) & (na <= TRAIN_BUCKETS[0][1])
    m1 = (~m0) & (ne <= TRAIN_BUCKETS[1][0])
    m2 = (~m0) & (~m1)
    sched = _bucket_step_schedule(bs_target, grad_accum_arg, dev, oracle_mode=oracle_mode, heavy_arch=heavy_arch)
    steps = []
    for b_id, bm in enumerate((m0, m1, m2)):
        b_idx = idx_np[bm]
        n_b = len(b_idx)
        if n_b == 0:
            continue
        max_e, max_a, m_bs, accum = sched[b_id]
        step_bs = m_bs * accum
        b_perm = rng.permutation(b_idx)
        if n_b >= step_bs:
            rem = n_b % step_bs
            if rem > 0 and compiled_cuda:
                need = step_bs - rem
                b_perm = np.concatenate([b_perm, rng.choice(b_perm, size=need, replace=True)])
            tot = len(b_perm)
            for s in range(0, tot, step_bs):
                sl = b_perm[s : min(s + step_bs, tot)]
                steps.append((max_e, max_a, m_bs, sl, len(sl)))
        else:
            if compiled_cuda:
                k_micro = max(1, math.ceil(n_b / m_bs))
                pad_tot = k_micro * m_bs
                if pad_tot > n_b:
                    b_perm = np.concatenate([b_perm, np.repeat(b_perm[:1], pad_tot - n_b)])
                steps.append((max_e, max_a, m_bs, b_perm, n_b))
            else:
                steps.append((max_e, max_a, min(m_bs, n_b), b_perm, n_b))
    rng.shuffle(steps)
    return steps


def build_parser():
    ap = argparse.ArgumentParser()
    ap.add_argument("--data", action="append", required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("--epochs", type=int, default=6)
    ap.add_argument("--bs", type=int, default=512)
    ap.add_argument("--lr", type=float, default=2e-3)
    ap.add_argument("--init", default=None, help="a run folder to start from (its net.pt, arch.json, critic.pt)")
    ap.add_argument("--arch", default="mlp", help="mlp, tx, txv2, txv3, or any preset in TXV2_PRESETS / TXV3_PRESETS")
    ap.add_argument("--holdout", default=None, help="cardtext.py's holdout.json: those cards' embeddings stay 0")
    ap.add_argument("--tx", default="{}", help="transformer config: JSON, or k=v pairs (e.g. preset=txv2-28m,buckets=32768)")
    ap.add_argument("--buckets", type=int, default=0, help="card vocabulary size for TxV2/V3 (4096 or 32768; 0 uses arch default)")
    ap.add_argument("--cardtext", default=None, help="explicit path to cardtext_v{2|3}_{4k|32k}.npy for TxV2/V3")
    ap.add_argument("--val-bins", type=int, default=0, help="HL-Gauss categorical value bins (e.g. 51; 0 uses arch default)")
    ap.add_argument("--value-weight", type=float, default=0.5)
    ap.add_argument("--belief-weight", type=float, default=0.2)
    ap.add_argument("--belief-count-weight", type=float, default=0.05, help="smooth-L1 count-calibration weight on sum(sigmoid(belief)) vs unseen hand size")
    ap.add_argument("--aux-weight", type=float, default=0.15, help="training-only auxiliary positional loss weight (0 disables)")
    ap.add_argument("--act-q-weight", type=float, default=0.2, help="per-action Q head BCE loss weight (0 disables)")
    ap.add_argument("--pruned-q-margin", type=float, default=0.03, help="soft Q margin keeping unvisited moves below worst visited move")
    ap.add_argument("--pruned-q-weight", type=float, default=0.10, help="weight on soft pruned-action Q margin penalty")
    ap.add_argument("--recency-decay", type=float, default=0.92, help="exponential recency decay per 100k newer decisions (1.0 = uniform; <= 1x/epoch)")
    ap.add_argument("--recency-half-life", type=int, default=0, help="optional explicit half-life in newer decisions (e.g. 750000; overrides --recency-decay)")
    ap.add_argument("--q-mix", type=float, default=0.4, help="weight on root search Q-value in value target when present")
    ap.add_argument("--td-lambda", type=float, default=0.0, help="forward-looking TD(lambda) value target across future search Q-values (0 = plain z)")
    ap.add_argument("--policy-recent", type=int, default=0, help="only train policy on the last N --data dirs (0 = all)")
    ap.add_argument("--legacy-replay-control", action="store_true", help=argparse.SUPPRESS)
    ap.add_argument("--balanced-replay", action="store_true", help="Sample recent rounds once and fill with stratified history")
    ap.add_argument("--recent-repeat", type=int, default=1, help="repeat policy_recent blocks K times per epoch (e.g. 4 for new Obs-v6 rounds)")
    ap.add_argument("--pol-old-weight", type=float, default=0.0, help="policy weight for older dirs when --policy-recent > 0 (e.g. 0.50 prevents overfitting)")
    ap.add_argument("--seed", type=int, default=0, help="RNG seed for data shuffling, block sampling, and dropout diversity")
    ap.add_argument("--oracle-mode", action="store_true", help="train Perfect-Information Oracle Tx/TxV2/TxV3 seeing opponent hidden hand")
    ap.add_argument("--oracle-hid-drop", type=float, default=0.20, help="stochastic hidden-hand card masking probability during --oracle-mode training")
    ap.add_argument("--oracle-dir", default=None, help="frozen Perfect-Information Oracle or Teacher dir for value & act_q distillation")
    ap.add_argument("--oracle-mix", type=float, default=0.35, help="weight on oracle prediction in value/act_q targets when --oracle-dir is set")
    ap.add_argument("--teacher-no-hid", action="store_true", help="evaluate --oracle-dir as an imperfect-information teacher (skip hidden hand concat)")
    ap.add_argument("--cache-oracle", nargs="?", const=1, type=int, default=1, help="precompute frozen --oracle-dir targets once before epoch 1 (1=on, 0=off)")
    ap.add_argument("--oracle-cache-dir", default=None, help="local directory for persistent per-round Oracle target .npz sidecars")
    ap.add_argument("--oracle-cache-repo", default=None, help="optional HF dataset repo for persistent per-round Oracle target .npz sidecars")
    ap.add_argument("--samples-per-epoch", type=int, default=0, help="cap/stage this many decisions per epoch onto GPU (0 = all)")
    ap.add_argument("--max-per-dir", type=int, default=0, help="cap decisions read per recent --data dir (0 = all)")
    ap.add_argument("--max-old-per-dir", type=int, default=0, help="cap decisions read per older (value-only) --data dir (0 = all)")
    ap.add_argument("--no-critic", action="store_true", help="skip loading hid and training the PPO Critic")
    ap.add_argument("--upgrade-val-mlp", action="store_true", help="upgrade a v1 Tx checkpoint to the regularized 2-layer val_mlp head")
    ap.add_argument("--upgrade-glob-f", type=int, default=0, help="zero-loss expand glob_f on --init warm-start (e.g. 97)")
    ap.add_argument("--upgrade-val-bins", type=int, default=0, help="upgrade scalar value head to HL-Gauss N bins (e.g. 51)")
    ap.add_argument("--upgrade-buckets", type=int, default=0, help="warm-start upgrade TxV2/V3 card table (e.g. 4096 -> 32768) preserving CardAdapter & trunk")
    ap.add_argument("--upgrade-obsv5", action="store_true", help="zero-loss warm-start upgrade TxV2 from Obs-v4 (49/65/97/1) to Obs-v5 (65/77/113/3)")
    ap.add_argument("--upgrade-obsv6", action="store_true", help="zero-loss warm-start upgrade TxV2/V3 to Obs-v6 (81/93/129/3 + 12-threat)")
    ap.add_argument("--upgrade-arch", default=None, help="function-preserving architecture/depth/width upgrade target (e.g. txv3-85m, txv3-40m)")
    ap.add_argument("--threat-weight", type=float, default=0.0, help="hidden-hand 8/12-threat BCE auxiliary loss weight")
    ap.add_argument("--opt-pol-weight", type=float, default=0.0, help="KataGo optimistic surprise-weighted policy loss weight")
    ap.add_argument("--opt", default="adamw", choices=["adamw", "muon"], help="optimizer: adamw or muon (2D hidden matrices)")
    ap.add_argument("--muon-lr", type=float, default=0.012, help="max lr for Muon 2D matrix group")
    ap.add_argument("--nodc-lr-mult", type=float, default=1.5, help="LR multiplier on 1D/bias/pool_q/pool_scale parameters under MuonHybrid")
    ap.add_argument("--drop", type=float, default=0.0, help="training-only dropout inside Tx blocks")
    ap.add_argument("--val-drop", type=float, default=-1.0, help="override value-head dropout probability (>= 0 overrides arch 0.10 default)")
    ap.add_argument("--val-trunk-scale", type=float, default=1.0, help="scale value gradient entering shared trunk (1.0=full, 0.25=damped)")
    ap.add_argument("--unfreeze-pool", action="store_true", help="wake up dormant TxV3 pool_scale[4:] queries stuck near 0 on warm-start")
    ap.add_argument("--card-id-drop", type=float, default=0.0, help="training-only probability of dropping learned card-ID residual while keeping BGE card-text projection")
    ap.add_argument("--val-wd", type=float, default=5e-2, help="weight decay on value head parameters")
    ap.add_argument("--val-prob", type=float, default=0.50, help="per-decision probability of including value/aux loss")
    ap.add_argument("--detach-val", action="store_true", help="stop value/aux gradients from entering the shared transformer trunk")
    ap.add_argument("--val-stop-tol", type=float, default=0.004, help="held-out value loss rise before freezing trunk value grad")
    ap.add_argument("--no-refit-value", action="store_true", help="never reset/refit the value head at end of training")
    ap.add_argument("--force-refit-value", action="store_true", help="force end-of-run value refit even when EMA or Oracle distillation is active")
    ap.add_argument("--ema", type=float, default=0.0, help="EMA decay for exported weights (e.g. 0.995; 0 disables)")
    ap.add_argument("--amp", type=int, default=-1, help="1: bf16 autocast on GPU; -1: auto at bs >= 1024")
    ap.add_argument("--bucket-batch", type=int, default=1, help="1: 16-byte-aligned static length-bucketed batching (32/64/112); 0: legacy N_ENT=96")
    ap.add_argument("--grad-accum", type=int, default=0, help="gradient accumulation steps (0 = auto bucket-proportional 1/2/4 at bs>=2048 on CUDA)")
    ap.add_argument("--grad-ckpt", type=int, default=0, help="activation checkpointing stride on encoder blocks (0=off, 1=every block, 2=every 2nd block)")
    ap.add_argument("--gpu-data-gb", type=float, default=5.0, help="keep whole dataset on GPU when <= this many GB")
    ap.add_argument("--pin-cpu", type=int, default=1, help="1: pin CPU dataset tensors on CUDA when not staging")
    ap.add_argument("--stage-chunk", type=int, default=512_000, help="max decisions staged to GPU at once (~2.47 GB VRAM)")
    ap.add_argument("--vram-frac", type=float, default=0.0, help="explicit CUDA per-process VRAM fraction cap (0 = auto)")
    ap.add_argument("--micro-sleep-ms", type=float, default=0.0, help="sleep after each microbatch backward to keep desktop WDDM smooth")
    ap.add_argument("--low-priority", action="store_true", help="run at IDLE_PRIORITY_CLASS / nice 19 with capped CPU threads")
    ap.add_argument("--compile", action="store_true", help="use static-bucketed torch.compile(dynamic=False) on CUDA")
    ap.add_argument("--compact", action="store_true", help="compact multi-shard --data dirs before reading")
    return ap


def train_main(argv=None, shared_data=None):
    args = build_parser().parse_args(argv)
    os.makedirs(args.out, exist_ok=True)
    if args.low_priority:
        if os.name == "nt":
            try:
                import ctypes
                ctypes.windll.kernel32.SetPriorityClass(ctypes.windll.kernel32.GetCurrentProcess(), 0x00000040)
            except Exception:
                pass
        elif hasattr(os, "nice"):
            try:
                os.nice(19)
            except OSError:
                pass
        torch.set_num_threads(2)
    if args.seed:
        torch.manual_seed(args.seed)
        np.random.seed(args.seed)
        if torch.cuda.is_available():
            torch.cuda.manual_seed_all(args.seed)
    dev = device()
    if dev.type == "cuda" and torch.cuda.is_available():
        idx_d = dev.index if dev.index is not None else torch.cuda.current_device()
        if args.vram_frac > 0.0:
            try:
                torch.cuda.set_per_process_memory_fraction(min(max(float(args.vram_frac), 0.15), 0.95), idx_d)
            except Exception:
                pass
        elif os.name == "nt" and torch.cuda.get_device_properties(idx_d).total_memory < 18 * (2**30):
            try:
                torch.cuda.set_per_process_memory_fraction(0.74, idx_d)
            except Exception:
                pass
    t0 = time.time()
    if args.compact:
        for d in args.data:
            if os.path.isdir(d):
                compact_dir(d, cardtext_path=args.cardtext)
    # Determine the model's target card vocabulary (4096 vs 32768) before loading Data so mixed 4k/32k rounds harmonize cleanly
    target_buckets = 4096
    if args.upgrade_buckets > 0:
        target_buckets = int(args.upgrade_buckets)
    elif args.buckets > 0:
        target_buckets = int(args.buckets)
    elif args.init:
        af = f"{args.init}/arch.json" if os.path.exists(f"{args.init}/arch.json") else (f"{args.init}/meta.json" if os.path.exists(f"{args.init}/meta.json") else None)
        if af:
            target_buckets = int(json.load(open(af)).get("buckets", 4096))
    elif args.arch in ("txv2", "txv3") or args.arch in TXV2_PRESETS or args.arch in TXV3_PRESETS:
        target_buckets = int(tx_sizes(args.tx).get("buckets", 32768))

    need_hid = (not args.no_critic) or args.oracle_mode or (bool(args.oracle_dir) and not args.teacher_no_hid)
    if shared_data is not None:
        data = shared_data
    else:
        data = Data(
            args.data,
            load_critic=need_hid,
            max_per_dir=args.max_per_dir,
            max_old_per_dir=args.max_old_per_dir,
            policy_recent=args.policy_recent,
            td_lambda=args.td_lambda,
            target_buckets=target_buckets,
            cardtext_path=args.cardtext,
        )
        print(f"TRAIN {len(data)} decisions from {len(data.infos)} games, {time.time() - t0:.1f} s to read (target_buckets={target_buckets})", flush=True)

    oracle_net = None
    if args.oracle_dir and args.oracle_mix > 0.0:
        if (getattr(data, "oracle_v", None) is not None or getattr(data, "oracle_probs", None) is not None) and bool(args.cache_oracle):
            print(f"TRAIN reusing pre-cached oracle targets on shared_data (mix={args.oracle_mix})", flush=True)
        else:
            oracle_upgrade_bk = 0
            o_af = f"{args.oracle_dir}/arch.json" if os.path.exists(f"{args.oracle_dir}/arch.json") else None
            if o_af and target_buckets == 32768 and int(json.load(open(o_af)).get("buckets", 4096)) == 4096:
                oracle_upgrade_bk = 32768
            oracle_net = load_dir(args.oracle_dir, dev, upgrade_buckets=oracle_upgrade_bk).eval()
            for p in oracle_net.parameters():
                p.requires_grad_(False)
            print(f"TRAIN oracle distillation from {args.oracle_dir} ({params(oracle_net)} params, buckets={getattr(oracle_net, 'buckets', 4096)}, mix={args.oracle_mix}, hid={not args.teacher_no_hid})", flush=True)
            if args.cache_oracle:
                can_persist = (args.max_per_dir == 0 and args.max_old_per_dir == 0)
                data.oracle_v, data.oracle_probs, data.oracle_act_q = load_or_compute_oracle_targets(
                    oracle_net,
                    args.oracle_dir,
                    data,
                    args.data,
                    dev,
                    bs=max(args.bs, 1024),
                    cache_dir=args.oracle_cache_dir if can_persist else None,
                    hf_cache_repo=args.oracle_cache_repo if can_persist else None,
                    hf_token=os.environ.get("HF_TOKEN"),
                    use_hid=(not args.teacher_no_hid),
                )
                del oracle_net
                oracle_net = None
                if shared_data is None and args.no_critic and not args.oracle_mode:
                    data.load_critic = False
                    data.hid = np.zeros((0, data.ents.shape[1]), dtype=np.float16)
                    data.hid_ids = np.zeros(0, dtype=np.uint16)
                    data.n_hid = np.zeros_like(data.n_hid)
                    data.hid_off = np.zeros(len(data) + 1, dtype=np.int64)
                if dev.type == "cuda":
                    torch.cuda.empty_cache()

    where, size = data.place(dev, args.gpu_data_gb, pin_cpu=bool(args.pin_cpu))
    print(f"TRAIN data {size:.1f} GB on {where} (pinned={data._pinned})", flush=True)
    amp = (args.amp == 1 or (args.amp == -1 and args.bs >= 1024)) and dev.type == "cuda"
    feat_dt = torch.bfloat16 if amp else None
    pol_min_run = max(0, len(args.data) - args.policy_recent) if args.policy_recent > 0 else 0

    held = ((data.game // 2) % 10) == 0
    train_idx, test_idx = np.nonzero(~held)[0], np.nonzero(held)[0]
    critic = None if args.no_critic else Critic().to(dev)
    eff_vdrop = args.val_drop if args.val_drop >= 0.0 else None
    if args.init:
        eff_vb = args.upgrade_val_bins if args.upgrade_val_bins > 0 else args.val_bins
        net = load_dir(
            args.init,
            dev,
            upgrade_val_mlp=args.upgrade_val_mlp,
            drop=args.drop,
            val_drop=eff_vdrop,
            val_trunk_scale=args.val_trunk_scale,
            unfreeze_pool=bool(args.unfreeze_pool),
            upgrade_glob_f=args.upgrade_glob_f,
            upgrade_val_bins=eff_vb,
            upgrade_threat=(args.threat_weight > 0),
            upgrade_buckets=args.upgrade_buckets,
            upgrade_obsv5=args.upgrade_obsv5,
            upgrade_obsv6=args.upgrade_obsv6,
            upgrade_arch=args.upgrade_arch,
            grad_ckpt=args.grad_ckpt,
            cardtext_path=args.cardtext,
        )
        if critic is not None:
            cpath = os.path.join(args.init, "critic.pt")
            if os.path.exists(cpath):
                critic.load_state_dict(torch.load(cpath, map_location=dev))
    else:
        is_v23 = args.arch in ("txv2", "txv3") or args.arch in TXV2_PRESETS or args.arch in TXV3_PRESETS
        is_tx_family = (args.arch == "tx") or is_v23
        kw = tx_sizes(args.tx) if is_tx_family else {}
        if is_tx_family and args.drop > 0:
            kw["drop"] = args.drop
        if args.arch == "tx" and args.threat_weight > 0:
            kw["threat_head"] = 1
        if args.val_bins > 0:
            kw["val_bins"] = args.val_bins
            if args.arch == "tx":
                kw["val_mlp"] = 1
        if is_v23:
            if eff_vdrop is not None:
                kw["val_drop"] = float(eff_vdrop)
            if args.val_trunk_scale < 1.0:
                kw["val_trunk_scale"] = float(args.val_trunk_scale)
            if args.buckets > 0:
                kw["buckets"] = args.buckets
            if args.cardtext:
                kw["cardtext_path"] = args.cardtext
            if args.card_id_drop > 0:
                kw["id_drop"] = float(args.card_id_drop)
            if args.grad_ckpt > 0:
                kw["grad_ckpt"] = int(args.grad_ckpt)
        net = build({"arch": args.arch, **kw}).to(dev)

    aux_head = None
    aux_loaded = False
    if args.aux_weight > 0:
        if isinstance(net, TxV2):
            aux_in = (1 + net.pool_queries) * net.d + net.glob_f
        elif isinstance(net, Tx):
            aux_in = 3 * net.d + net.glob_f
        else:
            aux_in = net.trunk2.out_features
        aux_head = AuxHead(aux_in, out_dim=AUX_OUT_DIM).to(dev)
        if args.init:
            apath = os.path.join(args.init, "aux_head.pt")
            if os.path.exists(apath):
                try:
                    asd = torch.load(apath, map_location=dev)
                    if all( k in asd and asd[k].shape == v.shape for k, v in aux_head.state_dict().items() ):
                        aux_head.load_state_dict(asd)
                        aux_loaded = True
                except Exception:
                    aux_loaded = False
    act_q_head = None
    if args.act_q_weight > 0 and getattr(net, "act_q_head", None) is None:
        aq_in = net.d if isinstance(net, (Tx, TxV2)) else net.act2.out_features
        act_q_head = ActQHead(aq_in).to(dev)
    threat_head = None
    if args.threat_weight > 0 and getattr(net, "threat", None) is None:
        th_in = (3 * net.d + net.glob_f) if isinstance(net, Tx) else net.trunk2.out_features
        threat_head = ThreatHead(th_in, out_dim=BELIEF_META_F).to(dev)

    print(
        f"TRAIN net {params(net)} params"
        + (f", critic {params(critic)}" if critic is not None else ", no-critic")
        + (f", aux {params(aux_head)}" if aux_head is not None else "")
        + f", bs {args.bs}, bucket_batch={bool(args.bucket_batch)}, grad_ckpt={args.grad_ckpt}, bf16={amp}, on {dev}",
        flush=True,
    )
    if args.card_id_drop > 0 and hasattr(net, "emb") and hasattr(net.emb, "id_drop"):
        net.emb.id_drop = float(args.card_id_drop)
        print(f"TRAIN card_id_drop={net.emb.id_drop:.2f} (inverted per-card-id dropout; text projection always kept)", flush=True)
    if args.holdout:
        ids = torch.tensor(json.load(open(args.holdout))["ids"], device=dev)
        weight = net.emb.emb_id if hasattr(net.emb, "emb_id") else net.emb.weight
        with torch.no_grad():
            weight[ids] = 0
        weight.register_hook(lambda g: g.index_fill(0, ids, 0))
        print(f"TRAIN holding out {len(ids)} card buckets", flush=True)

    # Separate weight decay for value head (val_wd) and TxV2/V3 card-ID residual table (1e-2)
    vh_ids = {id(p) for p in value_head_params(net)}
    cid_param = getattr(getattr(net, "emb", None), "emb_id", None)
    cid_ids = {id(cid_param)} if cid_param is not None else set()
    vh_params = [p for p in net.parameters() if id(p) in vh_ids]
    cid_params = [p for p in net.parameters() if id(p) in cid_ids]
    extra_params = []
    if critic is not None:
        extra_params += list(critic.parameters())
    if aux_head is not None:
        extra_params += list(aux_head.parameters())
    if act_q_head is not None:
        extra_params += list(act_q_head.parameters())
    if threat_head is not None:
        extra_params += list(threat_head.parameters())
    if args.opt == "muon":
        skip_prefixes = ("emb.", "glob_in.", "ent_in.", "act_in.", "belief.", "threat.", "abias.", "query.", "act_q_head.")
        nodc_suffixes = ("rel_bias", "stack_bias", "act_rel_bias", "pool_q", "pool_scale", "belief_bias")
        muon_p, adam_base, adam_nodc, chunk_map = [], [], [], {}
        for n_p, p in net.named_parameters():
            if id(p) in vh_ids or id(p) in cid_ids:
                continue
            if p.ndim < 2 or n_p.endswith(nodc_suffixes):
                adam_nodc.append(p)
            elif p.ndim == 2 and not n_p.startswith(skip_prefixes) and min(p.shape) >= 32:
                muon_p.append(p)
                if n_p.endswith(("qkv.weight", "s_qkv.weight")):
                    chunk_map[id(p)] = 3
                elif n_p.endswith(("act_kv.weight", "pool_kv.weight", "x_kv.weight", "w12.weight")):
                    chunk_map[id(p)] = 2
            else:
                adam_base.append(p)
        nodc_lr = args.lr * max(1.0, float(args.nodc_lr_mult))
        param_groups = [
            {"params": muon_p, "lr": args.muon_lr, "weight_decay": 1e-4, "is_muon": True},
            {"params": adam_base + extra_params, "lr": args.lr, "weight_decay": 1e-4, "is_muon": False},
            {"params": adam_nodc, "lr": nodc_lr, "weight_decay": 0.0, "is_muon": False},
            {"params": vh_params, "lr": args.lr, "weight_decay": args.val_wd, "is_muon": False},
        ]
        max_lrs = [args.muon_lr, args.lr, nodc_lr, args.lr]
        if cid_params:
            param_groups.append({"params": cid_params, "lr": args.lr, "weight_decay": 1e-2, "is_muon": False})
            max_lrs.append(args.lr)
        opt = MuonHybrid(param_groups, chunk_map=chunk_map)
        print(f"TRAIN optimizer=MuonHybrid (muon_2d={len(muon_p)} tensors, split_proj={len(chunk_map)} @ lr={args.muon_lr}, adamw @ lr={args.lr}, nodc_lr={nodc_lr:.6g})", flush=True)
    else:
        base_params = [p for p in net.parameters() if id(p) not in vh_ids and id(p) not in cid_ids]
        param_groups = [
            {"params": base_params + extra_params, "weight_decay": 1e-4},
            {"params": vh_params, "weight_decay": args.val_wd},
        ]
        if cid_params:
            param_groups.append({"params": cid_params, "weight_decay": 1e-2})
        opt = torch.optim.AdamW(param_groups, lr=args.lr, fused=dev.type == "cuda")
        max_lrs = args.lr

    # Decide per-epoch decision budget (auto-stage onto GPU when data spilled to CPU on CUDA!)
    use_staging = (dev.type == "cuda" and where.type == "cpu")
    use_block_sampling = bool(
        (0.0 < args.recency_decay < 1.0)
        or args.recency_half_life > 0
        or (args.recent_repeat > 1 and pol_min_run > 0)
        or args.samples_per_epoch > 0
    )
    rng_est = np.random.default_rng(args.seed + 7919)
    if args.balanced_replay:
        epoch_samples = args.samples_per_epoch if args.samples_per_epoch > 0 else len(data)
        est_train_per_ep = max(args.bs, int(min(epoch_samples, len(data)) * 0.90))
    elif use_staging or use_block_sampling:
        default_ep_s = 2_000_000 if use_staging else len(data)
        epoch_samples = args.samples_per_epoch if args.samples_per_epoch > 0 else default_ep_s
        est_blks = _select_epoch_blocks(
            data, epoch_samples, pol_min_run, rng_est,
            recency_decay=args.recency_decay, recency_half_life=args.recency_half_life,
            recent_repeat=args.recent_repeat, legacy_control=args.legacy_replay_control,
        )
        est_train_per_ep = max(args.bs, int(len(est_blks) * 512 * 0.90))
    else:
        epoch_samples = len(train_idx)
        est_train_per_ep = len(train_idx)
    # Include bucket-padding slack (+2 steps/epoch) so OneCycleLR reaches its cosine tail cleanly without overshooting total_steps
    steps = max(1, args.epochs * (math.ceil(est_train_per_ep / args.bs) + (2 if args.bucket_batch else 0)))
    sched = torch.optim.lr_scheduler.OneCycleLR(opt, max_lr=max_lrs, total_steps=steps, pct_start=0.1)

    compiled_cuda = bool(args.compile and dev.type == "cuda")
    use_buckets = bool(args.bucket_batch)
    is_heavy_arch = bool(getattr(net, "d", 0) >= 640 or getattr(net, "layers", 0) >= 18)
    if compiled_cuda:
        os.environ.setdefault("TORCHINDUCTOR_FX_GRAPH_CACHE", "1")
        if hasattr(torch, "_dynamo") and hasattr(torch._dynamo, "config"):
            torch._dynamo.config.cache_size_limit = max(128, int(getattr(torch._dynamo.config, "cache_size_limit", 8)))
            torch._dynamo.config.recompile_limit = max(128, int(getattr(torch._dynamo.config, "recompile_limit", 8)))
            if hasattr(torch._dynamo.config, "accumulated_cache_size_limit"):
                torch._dynamo.config.accumulated_cache_size_limit = max(
                    1024, int(getattr(torch._dynamo.config, "accumulated_cache_size_limit", 64))
                )
        train_net = torch.compile(net, dynamic=(not use_buckets), mode="default")
    else:
        train_net = net

    # Store ONLY learnable parameters in EMA (never duplicate 151 MB `emb.text` static buffer or `_foreach_lerp_` it!)
    ema_sd = {k: p.detach().clone() for k, p in net.named_parameters()} if args.ema > 0 else None
    ema_fp_dst, ema_fp_src = [], []
    if ema_sd is not None:
        for k, p in net.named_parameters():
            if p.is_floating_point():
                ema_fp_dst.append(ema_sd[k])
                ema_fp_src.append(p)

    def _step_ema():
        if ema_sd is None:
            return
        with torch.no_grad():
            if ema_fp_dst:
                torch._foreach_lerp_(ema_fp_dst, ema_fp_src, 1.0 - args.ema)

    opt_ws_ema = torch.tensor(0.01, device=dev, dtype=torch.float32) if args.opt_pol_weight > 0 else None
    all_clip_params = list(net.parameters()) + extra_params
    use_emb_grad_cache = bool(
        isinstance(net, TxV2)
        and hasattr(net, "emb")
        and hasattr(net.emb, "projected_text")
        and not getattr(net.emb, "_frozen", True)
        and getattr(net.emb, "text", None) is not None
    )

    # Pre-warm static `(m_bs, max_e, max_a)` Triton graphs before Epoch 1 so mid-training hits 0 recompilations!
    if compiled_cuda and use_buckets and len(train_idx) > 0:
        t_wu = time.time()
        sched_wu = _bucket_step_schedule(
            args.bs, args.grad_accum, dev, oracle_mode=args.oracle_mode, heavy_arch=is_heavy_arch
        )
        for max_e, max_a, m_bs, _ in sched_wu:
            wu_idx = np.resize(train_idx[: min(len(train_idx), m_bs)], m_bs)
            wb = data.batch(wu_idx, dev, trim=False, max_e=max_e, max_a=max_a, feat_dtype=feat_dt)
            with torch.autocast("cuda", dtype=torch.bfloat16, enabled=amp):
                pt_wu = net.emb.projected_text().detach().requires_grad_(True) if use_emb_grad_cache else None
                out_w = losses(
                    train_net, critic, aux_head, wb,
                    q_mix=args.q_mix, pol_min_run=pol_min_run, pol_old_weight=args.pol_old_weight,
                    val_prob=1.0, detach_val=args.detach_val, detach_aux=args.detach_val,
                    oracle_net=oracle_net, oracle_mix=args.oracle_mix, oracle_mode=args.oracle_mode,
                    oracle_hid_drop=args.oracle_hid_drop,
                    act_q_head=act_q_head, act_q_weight=args.act_q_weight,
                    pruned_q_margin=args.pruned_q_margin, pruned_q_weight=args.pruned_q_weight,
                    opt_pol_weight=0.0, opt_ws_ema=None,
                    threat_head=threat_head, threat_weight=args.threat_weight,
                    belief_count_weight=args.belief_count_weight,
                    proj_text=pt_wu,
                )
                w_loss = out_w[0] + out_w[1] + out_w[2] + out_w[4] + out_w[8] + out_w[9]
            opt.zero_grad(set_to_none=True)
            w_loss.backward()
            opt.zero_grad(set_to_none=True)
        torch.cuda.synchronize(dev)
        print(f"TRAIN pre-warmed {len(sched_wu)} static bucket shapes in {time.time() - t_wu:.1f} s (0 runtime recompiles)", flush=True)

    rng = np.random.default_rng(args.seed)
    report = {"decisions": int(len(data)), "held_out": int(len(test_idx)), "epochs": []}
    best_critic = (float("inf"), None)
    value_on, best_value = True, float("inf")
    step_count = 0
    integrated_lr = 0.0

    # Pre-fit freshly initialized AuxHead on frozen trunk (<0.5 s) when continuing from a checkpoint without aux_head.pt
    # so random AuxHead weights never shock the pretrained encoder on Epoch 1!
    if args.init and aux_head is not None and not aux_loaded and len(train_idx) > 0:
        orig_req = [(p, p.requires_grad) for p in net.parameters()]
        for p, _ in orig_req:
            p.requires_grad_(False)
        aux_opt = torch.optim.AdamW(aux_head.parameters(), lr=3e-3, weight_decay=1e-4)
        net.eval()
        wu_perm = rng.permutation(train_idx)[: min(len(train_idx), 20 * 512)]
        for wi in range(0, len(wu_perm), 512):
            wb_a = data.batch(wu_perm[wi : wi + 512], dev, trim=False, max_e=63, max_a=24, feat_dtype=feat_dt)
            with torch.autocast("cuda", dtype=torch.bfloat16, enabled=amp):
                aux_l = losses(
                    net, None, aux_head, wb_a,
                    q_mix=args.q_mix, val_prob=1.0, detach_val=True, detach_aux=True,
                )[4]
            aux_opt.zero_grad(set_to_none=True)
            aux_l.backward()
            aux_opt.step()
        for p, req in orig_req:
            p.requires_grad_(req)
        net.train()
        print("TRAIN pre-warmed fresh AuxHead on frozen trunk (20 steps)", flush=True)
    elif aux_loaded:
        print(f"TRAIN loaded AuxHead state from {args.init}/aux_head.pt", flush=True)

    # Evaluate parent checkpoint on the exact current held-out split so cross-generation value drift cannot bypass val_stop_tol
    if args.init and not args.upgrade_arch and len(test_idx) > 0:
        ev_init = evaluate(net, critic, data, test_idx, dev, pol_min_run=pol_min_run, oracle_mode=args.oracle_mode, max_eval=50_000)
        report["init_eval"] = ev_init
        best_value = ev_init["value_logloss"]
        print(
            f"TRAIN init eval: held out {json.dumps({k: round(v, 4) if isinstance(v, float) else v for k, v in ev_init.items()})}",
            flush=True,
        )

    def _forward_loss(mb, proj_text=None):
        out_l = losses(
            train_net, critic, aux_head, mb,
            q_mix=args.q_mix, pol_min_run=pol_min_run, pol_old_weight=args.pol_old_weight,
            val_prob=args.val_prob, detach_val=(args.detach_val or not value_on), detach_aux=args.detach_val,
            oracle_net=oracle_net, oracle_mix=args.oracle_mix, oracle_mode=args.oracle_mode,
            oracle_hid_drop=args.oracle_hid_drop,
            act_q_head=act_q_head, act_q_weight=args.act_q_weight,
            pruned_q_margin=args.pruned_q_margin, pruned_q_weight=args.pruned_q_weight,
            opt_pol_weight=args.opt_pol_weight, opt_ws_ema=opt_ws_ema,
            threat_head=threat_head, threat_weight=args.threat_weight,
            belief_count_weight=args.belief_count_weight,
            proj_text=proj_text,
        )
        pol, val, bel, crit, aux = out_l[:5]
        aq_loss, th_loss = out_l[8], out_l[9]
        loss = (
            pol
            + args.value_weight * val
            + args.belief_weight * bel
            + (0.5 * crit if critic is not None else 0.0)
            + (args.aux_weight if value_on else 0.0) * aux
            + args.act_q_weight * aq_loss
            + args.threat_weight * th_loss
        )
        vec = torch.stack([pol.detach(), val.detach(), bel.detach(), crit.detach(), aux.detach(), aq_loss.detach(), th_loss.detach()]).float()
        return loss, vec

    def _train_step_accum(micro_batches, tl_acc):
        nonlocal step_count, integrated_lr
        k_acc = len(micro_batches)
        opt.zero_grad(set_to_none=True)
        step_vec = torch.zeros(7, device=dev)
        inv_k = 1.0 / float(max(k_acc, 1))
        # Exact GradCache on `CardEmbV2.projected_text()`: run `[32768, text_dim]` SwiGLU ONCE per optimizer step
        # instead of `2 * k_acc` times per step, and hold 0 MB of adapter activations during trunk backward!
        pt_leaf = None
        if use_emb_grad_cache:
            with torch.no_grad(), torch.autocast("cuda", dtype=torch.bfloat16, enabled=amp):
                pt_val = net.emb.projected_text()
            pt_leaf = pt_val.detach().requires_grad_(True)
        micro_sleep_s = max(0.0, float(args.micro_sleep_ms)) / 1000.0
        for mb in micro_batches:
            with torch.autocast("cuda", dtype=torch.bfloat16, enabled=amp):
                loss, vec = _forward_loss(mb, proj_text=pt_leaf)
                scaled_loss = loss * inv_k if k_acc > 1 else loss
            scaled_loss.backward()
            step_vec += vec * inv_k
            if micro_sleep_s > 0.0:
                if dev.type == "cuda":
                    torch.cuda.synchronize(dev)
                time.sleep(micro_sleep_s)
        if pt_leaf is not None and pt_leaf.grad is not None:
            with torch.autocast("cuda", dtype=torch.bfloat16, enabled=amp):
                pt_live = net.emb.projected_text()
            pt_live.backward(pt_leaf.grad.to(pt_live.dtype))
        grad_norm = torch.nn.utils.clip_grad_norm_(all_clip_params, 1.0)
        if not torch.isfinite(grad_norm) or not torch.isfinite(step_vec).all():
            raise RuntimeError(f"Non-finite training step {step_count}: grad_norm={float(grad_norm)}, loss_vec={step_vec.tolist()}")
        integrated_lr += float(opt.param_groups[0]["lr"])
        opt.step()
        step_count += 1
        if step_count < steps:
            sched.step()
        _step_ema()
        tl_acc += step_vec

    def _run_bucket_step(src, max_e, max_a, m_bs, step_idx, valid_len, tl_acc):
        tot_n = len(step_idx)
        mbs = []
        for s in range(0, tot_n, m_bs):
            sub = step_idx[s : min(s + m_bs, tot_n)]
            mb = src.batch(sub, dev, trim=False, max_e=max_e, max_a=max_a, feat_dtype=feat_dt)
            if valid_len < tot_n:
                lo_v = max(0, min(len(sub), valid_len - s))
                sw_t = torch.zeros(len(sub), device=dev, dtype=torch.float32)
                if lo_v > 0:
                    sw_t[:lo_v] = 1.0
                mb["_sample_w"] = sw_t
            mbs.append(mb)
        if mbs:
            _train_step_accum(mbs, tl_acc)

    for ep in range(args.epochs):
        ep_t0 = time.time()
        tl = torch.zeros(7, device=dev)
        nb = 0
        if args.balanced_replay:
            from phase8_replay import sample
            blocks, coverage = sample(data, args.data, epoch_samples, pol_min_run, rng,
                                      args.recency_decay, args.recency_half_life,
                                      min_history_frac=0.30)
            report.setdefault("replay", []).append(coverage)
            print(f"TRAIN replay unique={coverage['unique']} selected={coverage['selected']}", flush=True)
        if args.balanced_replay or use_staging or (args.samples_per_epoch > 0 and args.samples_per_epoch < len(train_idx)):
            if not args.balanced_replay:
                blocks = _select_epoch_blocks(
                    data, epoch_samples, pol_min_run, rng,
                    recency_decay=args.recency_decay, recency_half_life=args.recency_half_life,
                    recent_repeat=args.recent_repeat, legacy_control=args.legacy_replay_control,
                )
                rng.shuffle(blocks)
            chunk_blks = max(1, args.stage_chunk // 512) if args.stage_chunk > 0 else len(blocks)
            for ci in range(0, len(blocks), chunk_blks):
                view = data.stage_blocks(blocks[ci : ci + chunk_blks], None if args.balanced_replay else 512, dev)
                # Filter out held-out duplicate pairs on GPU cleanly (zero leakage!)
                v_train = torch.nonzero(((view.store["game"] // 2) % 10) != 0, as_tuple=False).squeeze(-1)
                if use_buckets:
                    b_steps = _build_interleaved_bucket_steps_gpu(
                        view.store, v_train, args.bs, args.grad_accum, dev, rng, compiled_cuda,
                        oracle_mode=args.oracle_mode, heavy_arch=is_heavy_arch,
                    )
                    for max_e, max_a, m_bs, sl, vlen in b_steps:
                        _run_bucket_step(view, max_e, max_a, m_bs, sl, vlen, tl)
                        nb += 1
                else:
                    perm = v_train[torch.randperm(len(v_train), device=dev)]
                    for i in range(0, len(perm), args.bs):
                        b = view.batch(perm[i : i + args.bs], dev, feat_dtype=feat_dt)
                        _train_step_accum([b], tl)
                        nb += 1
                del view, v_train
                if dev.type == "cuda":
                    torch.cuda.empty_cache()
        elif where.type == "cuda":
            if use_block_sampling:
                blocks = _select_epoch_blocks(
                    data, epoch_samples, pol_min_run, rng,
                    recency_decay=args.recency_decay, recency_half_life=args.recency_half_life,
                    recent_repeat=args.recent_repeat, legacy_control=args.legacy_replay_control,
                )
                if len(blocks) > 0:
                    cand_np = np.concatenate([np.arange(s, min(s + 512, len(data)), dtype=np.int64) for s in blocks])
                    cand_np = cand_np[((data.game[cand_np] // 2) % 10) != 0]
                    t_idx = torch.as_tensor(cand_np, dtype=torch.long, device=dev)
                else:
                    t_idx = torch.as_tensor(train_idx, dtype=torch.long, device=dev)
            else:
                t_idx = torch.as_tensor(train_idx, dtype=torch.long, device=dev)
            if use_buckets:
                b_steps = _build_interleaved_bucket_steps_gpu(
                    data.store, t_idx, args.bs, args.grad_accum, dev, rng, compiled_cuda,
                    oracle_mode=args.oracle_mode, heavy_arch=is_heavy_arch,
                )
                nb = len(b_steps)
                for max_e, max_a, m_bs, sl, vlen in b_steps:
                    _run_bucket_step(data, max_e, max_a, m_bs, sl, vlen, tl)
            else:
                perm = t_idx[torch.randperm(len(t_idx), device=dev)]
                nb = math.ceil(len(perm) / args.bs)
                for i in range(0, len(perm), args.bs):
                    b = data.batch(perm[i : i + args.bs], dev, feat_dtype=feat_dt)
                    _train_step_accum([b], tl)
        else:
            if use_buckets:
                b_steps = _build_interleaved_bucket_steps_cpu(
                    data, train_idx, args.bs, args.grad_accum, dev, rng, compiled_cuda,
                    oracle_mode=args.oracle_mode, heavy_arch=is_heavy_arch,
                )
                nb = len(b_steps)
                for max_e, max_a, m_bs, sl, vlen in b_steps:
                    _run_bucket_step(data, max_e, max_a, m_bs, sl, vlen, tl)
            else:
                perm = rng.permutation(train_idx)
                nb = math.ceil(len(perm) / args.bs)
                trim_cpu = None if not args.compile else False
                with ThreadPoolExecutor(1) as pool:
                    starts = list(range(0, len(perm), args.bs))
                    ahead = pool.submit(data.batch, perm[0 : args.bs], dev, trim_cpu)
                    for n_i, i in enumerate(starts):
                        b = ahead.result()
                        if n_i + 1 < len(starts):
                            ahead = pool.submit(data.batch, perm[starts[n_i + 1] : starts[n_i + 1] + args.bs], dev, trim_cpu)
                        _train_step_accum([b], tl)

        if dev.type == "cuda":
            torch.cuda.synchronize(dev)
        train_s = round(time.time() - ep_t0, 1)
        ev_t0 = time.time()
        ev = evaluate(net, critic, data, test_idx, dev, pol_min_run=pol_min_run, oracle_mode=args.oracle_mode, max_eval=50_000)
        ev["epoch"] = ep + 1
        ev["train_s"] = train_s
        ev["eval_s"] = round(time.time() - ev_t0, 1)
        ev["epoch_s"] = round(time.time() - ep_t0, 1)
        t_means = (tl / max(nb, 1)).tolist()
        ev["train"] = t_means[:5]
        ev["train_act_q"] = t_means[5]
        ev["train_threat"] = t_means[6]
        report["epochs"].append(ev)
        if critic is not None and ev["critic_logloss"] < best_critic[0]:
            best_critic = (ev["critic_logloss"], {k: v.detach().clone() for k, v in critic.state_dict().items()})
        print(
            f"TRAIN epoch {ep + 1}: held out {json.dumps({k: round(v, 4) if isinstance(v, float) else v for k, v in ev.items()})} ({time.time() - t0:.1f} s)",
            flush=True,
        )
        if value_on and ev["value_logloss"] > best_value + args.val_stop_tol:
            value_on = False
            report["value_stopped_after_epoch"] = ep
            print(f"TRAIN value stops training the trunk (held-out log loss {ev['value_logloss']:.4f} > {best_value:.4f})", flush=True)
        best_value = min(best_value, ev["value_logloss"])

    if ema_sd is not None:
        net.load_state_dict(ema_sd, strict=False)
        ev_ema = evaluate(net, critic, data, test_idx, dev, pol_min_run=pol_min_run, oracle_mode=args.oracle_mode, max_eval=50_000)
        report["ema_eval"] = ev_ema
        print(f"TRAIN EMA eval: {json.dumps({k: round(v, 4) if isinstance(v, float) else v for k, v in ev_ema.items()})}", flush=True)

    # Guard against clobbering EMA / Oracle-distilled / recency-weighted value heads with a fresh uniform refit
    allow_refit = args.force_refit_value or (
        not args.no_refit_value
        and ema_sd is None
        and not bool(args.oracle_dir)
        and not (0.0 < args.recency_decay < 1.0 or args.recency_half_life > 0)
    )
    if not value_on and not args.oracle_mode and allow_refit:
        refit_value(
            net, critic, data, train_idx, test_idx, dev, args.bs, report,
            q_mix=args.q_mix, oracle_net=oracle_net, oracle_mix=args.oracle_mix,
            recency_decay=args.recency_decay, recency_half_life=args.recency_half_life,
        )

    z = data.z[test_idx]
    report["train_stats"] = {
        "steps": int(step_count),
        "planned_steps": int(steps),
        "integrated_lr": round(float(integrated_lr), 6),
        "ema_retention": round(float(args.ema ** step_count), 4) if args.ema > 0 else 0.0,
    }
    report["value_coin_logloss"] = math.log(2)
    report["value_draw_share"] = float((z == 0.5).mean())
    ph = np.concatenate([data.pool_hand[data.pool_off[i] : data.pool_off[i + 1]] for i in test_idx[:20000]])
    r = ph.mean()
    report["belief_base_logloss"] = float(-(r * math.log(r) + (1 - r) * math.log(1 - r)))
    save_dir(net, args.out)
    if aux_head is not None:
        torch.save(aux_head.state_dict(), os.path.join(args.out, "aux_head.pt"))
    if critic is not None and best_critic[1] is not None:
        critic.load_state_dict(best_critic[1])
        report["critic_best_logloss"] = best_critic[0]
        torch.save(critic.state_dict(), os.path.join(args.out, "critic.pt"))
    if not args.oracle_mode and not isinstance(net, TxV2):
        export(net.cpu(), os.path.join(args.out, "net.pmnet"), {"trained": "train.py", "data": args.data, "epochs": args.epochs})
    with open(os.path.join(args.out, "report.json"), "w") as f:
        json.dump(report, f, indent=1)
    print(f"TRAIN wrote {args.out}; total {time.time() - t0:.1f} s; belief base log loss {report['belief_base_logloss']:.4f}", flush=True)
    return data


def main():
    train_main()


if __name__ == "__main__":
    main()
