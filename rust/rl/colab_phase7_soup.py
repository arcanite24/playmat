"""Model Soup Builder for TxV2 / TxV3 (Obs-v5 / Obs-v6, 32k) Checkpoints.

Features:
1. Linear folded `CardEmbV2.table()` souping: eliminates nonlinear `SwiGLU` weight-averaging
   distortion on zero-shot OOD cards by ridge-projecting the souped `CardAdapter`'s final linear
   layer onto the exact convex combination of member `projected_text()` tables `sum_k alpha_k P_k`
   and folding any tiny residual into `emb_id` so `net_soup.emb.table() == sum_k alpha_k table_k`
   to floating-point precision across all 32,768 buckets.
2. Optional Simplex convex weight optimization (`--calibrate-rounds <r1> <r2> ...`) on held-out
   `game % 10 == 0` decisions minimizing `policy_ce + 1.5 * value_logloss + 0.5 * belief_logloss`,
   automatically down-weighting or pruning degraded basins.
3. Optional post-soup `(tau_pol, tau_val)` temperature calibration folded directly into
   `(pol_q_ln, abias)` and `val_fc2` weights to counter Jensen logit-norm shrinkage.
4. Full backward compatibility: omitting `--calibrate-rounds` performs uniform `1/K` souping
   (with linear folded `CardEmbV2.table()` enabled by default), supporting both Hugging Face
   checkpoint names and local checkpoint directories.
"""

import argparse
import copy
import json
import math
import os
import sys

import numpy as np
import torch
import torch.nn.functional as F


def _weighted_state_dict(sds, weights):
    """Computes `sum_k weights[k] * sds[k]` in fp32 for floating-point tensors (preserving buffers/dtypes)."""
    w = [float(x) for x in weights]
    w_sum = sum(w)
    w = [x / w_sum for x in w]
    out = {}
    for k, v0 in sds[0].items():
        if v0.is_floating_point():
            acc = torch.zeros_like(v0, dtype=torch.float32)
            for wk, sd in zip(w, sds):
                if wk != 0.0:
                    acc.add_(sd[k].float(), alpha=wk)
            out[k] = acc.to(v0.dtype)
        else:
            out[k] = v0.clone()
    return out


def fold_card_table_into_soup(avg_sd, member_sds, weights, arch, rl_model, cardtext_path=None):
    """Ensures `net_soup.emb.table() == sum_k alpha_k * net_k.emb.table()` across all 32,768 buckets.

    First solves a closed-form regularized least-squares update on `emb.w3.weight` so `projected_text()`
    itself matches `P_bar = sum_k alpha_k P_k` even under training-time `card_id_drop`, then absorbs the
    remaining residual into `emb.emb_id` so inference `table()` is exact to `< 1e-6`.
    """
    if "emb.emb_id" not in avg_sd:
        return avg_sd

    w = [float(x) for x in weights]
    w_sum = sum(w)
    w = [x / w_sum for x in w]

    build_kw = dict(arch)
    if cardtext_path:
        build_kw["cardtext_path"] = cardtext_path

    def _load_emb_net(sd):
        net = rl_model.build(build_kw).eval()
        cur = net.state_dict()
        load_sd = dict(sd)
        if "emb.text" not in load_sd and "emb.text" in cur:
            load_sd["emb.text"] = cur["emb.text"]
        net.load_state_dict(load_sd, strict=False)
        return net

    with torch.no_grad():
        p_bar = None
        e_bar = torch.zeros_like(avg_sd["emb.emb_id"], dtype=torch.float32)
        for wk, sd in zip(w, member_sds):
            if wk == 0.0:
                continue
            nk = _load_emb_net(sd)
            pk = nk.emb.projected_text().detach().float()
            ek = nk.emb.emb_id.detach().float()
            p_bar = pk * wk if p_bar is None else (p_bar + pk * wk)
            e_bar.add_(ek, alpha=wk)

        soup_net = _load_emb_net(avg_sd)
        emb = soup_net.emb
        norm_mod = getattr(emb, "norm", None) or getattr(emb, "ln", None)

        # Closed-form ridge projection on final linear `w3` when standard SwiGLU CardEmbV2 is present
        if (
            norm_mod is not None
            and hasattr(emb, "w12")
            and hasattr(emb, "w3")
            and isinstance(emb.w3, torch.nn.Linear)
            and emb.w3.bias is None
            and not hasattr(emb, "res_blocks")
        ):
            txt_in = emb._norm_text() if hasattr(emb, "_norm_text") else norm_mod(emb.text.float())
            gate, val = emb.w12(txt_in.float()).chunk(2, dim=-1)
            h_act = (F.silu(gate) * val).double()  # [buckets, hidden] in fp64 for exact solve
            hid = h_act.shape[1]
            reg = 1e-4 * float(h_act.shape[0]) / float(max(1, hid))
            w3_avg = emb.w3.weight.detach().double()  # [dim, hidden]
            gram = h_act.T @ h_act + reg * torch.eye(hid, dtype=torch.float64)
            rhs = h_act.T @ p_bar.double() + reg * w3_avg.T
            try:
                w3_fit = torch.linalg.solve(gram, rhs).T.float().contiguous()
                if torch.isfinite(w3_fit).all():
                    emb.w3.weight.copy_(w3_fit)
                    avg_sd["emb.w3.weight"] = w3_fit.to(avg_sd["emb.w3.weight"].dtype)
            except RuntimeError:
                pass

        p_soup = emb.projected_text().detach().double()
        delta_p = p_bar.double() - p_soup
        folded_eid = (e_bar.double() + delta_p).float()
        avg_sd["emb.emb_id"] = folded_eid.to(avg_sd["emb.emb_id"].dtype)
    return avg_sd


def _eval_soup_metrics(net, batches, rl_model):
    """Evaluates `(composite, policy_ce, value_ll, belief_ll)` on pre-materialized held-out batches."""
    net.eval()
    pol_loss_sum, pol_cnt = 0.0, 0
    val_loss_sum, val_cnt = 0.0, 0
    bel_loss_sum, bel_cnt = 0.0, 0

    with torch.no_grad():
        for b in batches:
            logits, v, h = net(b)[:3]
            am = b["act_mask"]
            pi_full = b["target"] if "target" in b else b["pi"]
            has_pol = (b["has_pol"] if "has_pol" in b else (pi_full.sum(dim=-1) > 1e-4)) & am.any(dim=1)
            if has_pol.any():
                lg_p = logits[has_pol].float()
                am_p = am[has_pol]
                pi_p = pi_full[has_pol].float()
                lg_masked = lg_p.masked_fill(~am_p, -1e9)
                logp = F.log_softmax(lg_masked, dim=-1)
                ce = -(pi_p * torch.where(am_p, logp, torch.zeros_like(logp))).sum(dim=-1)
                pol_loss_sum += float(ce.sum().item())
                pol_cnt += int(has_pol.sum().item())

            mu = rl_model.hl_gauss_mean(v).clamp(1e-6, 1.0 - 1e-6)
            z = b["z"].float().clamp(0.0, 1.0)
            v_bce = -(z * torch.log(mu) + (1.0 - z) * torch.log(1.0 - mu))
            val_loss_sum += float(v_bce.sum().item())
            val_cnt += int(z.numel())

            pm = b["pool_mask"]
            if pm.any() and hasattr(net, "belief_logits"):
                bl = net.belief_logits(h, b["pool"]).float()
                bt = (b["pool_hand"] if "pool_hand" in b else b["hid"]).float()
                b_bce = F.binary_cross_entropy_with_logits(bl[pm], bt[pm], reduction="sum")
                bel_loss_sum += float(b_bce.item())
                bel_cnt += int(pm.sum().item())

    pol_ce = pol_loss_sum / max(1, pol_cnt)
    val_ll = val_loss_sum / max(1, val_cnt)
    bel_ll = bel_loss_sum / max(1, bel_cnt) if bel_cnt > 0 else 0.0
    comp = pol_ce + 1.5 * val_ll + 0.5 * bel_ll
    return comp, pol_ce, val_ll, bel_ll


def optimize_simplex_weights(member_sds, arch, batches, dev, rl_model, fold_cardtext=True, cardtext_path=None, outlier_tol=0.025):
    """Finds convex weights `alpha in Simplex^K` minimizing held-out composite loss directly in weight space."""
    k_cnt = len(member_sds)
    build_kw = dict(arch)
    if cardtext_path:
        build_kw["cardtext_path"] = cardtext_path
    net = rl_model.build(build_kw).to(dev).eval()
    base_buffers = {k: v.detach().cpu() for k, v in net.state_dict().items() if k not in member_sds[0]}

    def eval_weights(alpha):
        sd = _weighted_state_dict(member_sds, alpha)
        if fold_cardtext:
            sd = fold_card_table_into_soup(sd, member_sds, alpha, arch, rl_model, cardtext_path=cardtext_path)
        for bk, bv in base_buffers.items():
            sd.setdefault(bk, bv)
        net.load_state_dict(sd, strict=False)
        net.to(dev).eval()
        return _eval_soup_metrics(net, batches, rl_model)

    member_metrics = []
    for i in range(k_cnt):
        one_hot = [1.0 if j == i else 0.0 for j in range(k_cnt)]
        m = eval_weights(one_hot)
        member_metrics.append(m)
        print(
            f"  member[{i}]: comp={m[0]:.5f} (pol_ce={m[1]:.4f}, val_ll={m[2]:.4f}, bel_ll={m[3]:.4f})",
            flush=True,
        )

    best_single_idx = int(np.argmin([m[0] for m in member_metrics]))
    best_single_loss = member_metrics[best_single_idx][0]

    # Prune severely degraded outlier basins before Simplex optimization
    active = [i for i, m in enumerate(member_metrics) if m[0] <= best_single_loss + float(outlier_tol)]
    if not active:
        active = [best_single_idx]

    unif = [1.0 / len(active) if i in active else 0.0 for i in range(k_cnt)]
    best_alpha = list(unif)
    best_metrics = eval_weights(best_alpha)
    print(
        f"  uniform_active({active}): comp={best_metrics[0]:.5f} "
        f"(pol_ce={best_metrics[1]:.4f}, val_ll={best_metrics[2]:.4f}, bel_ll={best_metrics[3]:.4f})",
        flush=True,
    )

    # Check best single member & Boltzmann-weighted candidate
    e_best = [1.0 if i == best_single_idx else 0.0 for i in range(k_cnt)]
    if member_metrics[best_single_idx][0] < best_metrics[0]:
        best_alpha = list(e_best)
        best_metrics = member_metrics[best_single_idx]

    if len(active) >= 2:
        losses_act = np.array([member_metrics[i][0] for i in active], dtype=np.float64)
        for temp in (0.003, 0.010):
            sm = np.exp(-(losses_act - losses_act.min()) / temp)
            sm /= sm.sum()
            cand = [0.0] * k_cnt
            for idx_a, w_a in zip(active, sm):
                cand[idx_a] = float(w_a)
            m_cand = eval_weights(cand)
            if m_cand[0] < best_metrics[0]:
                best_alpha = cand
                best_metrics = m_cand

        # Coordinate / Frank-Wolfe simplex line search refinement in exact weight space
        for step_size in (0.35, 0.20, 0.10, 0.05):
            improved = True
            while improved:
                improved = False
                for idx_a in active:
                    vertex = [1.0 if j == idx_a else 0.0 for j in range(k_cnt)]
                    for sign in (1.0, -0.5):
                        if sign > 0:
                            cand = [(1.0 - step_size) * a + step_size * v for a, v in zip(best_alpha, vertex)]
                        else:
                            if best_alpha[idx_a] <= 1e-6 or len(active) < 2:
                                continue
                            cand = list(best_alpha)
                            delta = min(best_alpha[idx_a], 0.5 * step_size)
                            cand[idx_a] -= delta
                            rem_act = [j for j in active if j != idx_a]
                            for j in rem_act:
                                cand[j] += delta / len(rem_act)
                        s_c = sum(cand)
                        cand = [max(0.0, x / s_c) for x in cand]
                        m_cand = eval_weights(cand)
                        if m_cand[0] + 1e-6 < best_metrics[0]:
                            best_alpha = cand
                            best_metrics = m_cand
                            improved = True
                            break
                    if improved:
                        break

    return best_alpha, best_metrics, member_metrics


def calibrate_and_fold_temperatures(soup_sd, arch, batches, dev, rl_model, cardtext_path=None):
    """Fits `(tau_pol, tau_val)` (`s_pol = 1/tau_pol, s_val = 1/tau_val in [0.85, 1.25]`) on held-out
    batches and folds them losslessly into `(pol_q_ln, abias)` and `val_fc2` / `value` weights."""
    build_kw = dict(arch)
    if cardtext_path:
        build_kw["cardtext_path"] = cardtext_path
    net = rl_model.build(build_kw).to(dev).eval()
    load_sd = dict(soup_sd)
    cur = net.state_dict()
    if "emb.text" not in load_sd and "emb.text" in cur:
        load_sd["emb.text"] = cur["emb.text"]
    net.load_state_dict(load_sd, strict=False)
    net.to(dev).eval()

    pol_logits_list, pol_masks_list, pol_pi_list = [], [], []
    val_logits_list, val_z_list = [], []

    with torch.no_grad():
        for b in batches:
            logits, v, _ = net(b)[:3]
            am = b["act_mask"]
            pi_full = b["target"] if "target" in b else b["pi"]
            has_pol = (b["has_pol"] if "has_pol" in b else (pi_full.sum(dim=-1) > 1e-4)) & am.any(dim=1)
            if has_pol.any():
                pol_logits_list.append(logits[has_pol].detach().float().cpu())
                pol_masks_list.append(am[has_pol].detach().cpu())
                pol_pi_list.append(pi_full[has_pol].detach().float().cpu())
            val_logits_list.append(v.detach().float().cpu())
            val_z_list.append(b["z"].detach().float().cpu().clamp(0.0, 1.0))

    s_pol = 1.0
    if pol_logits_list:
        all_lg = torch.cat(pol_logits_list, dim=0)
        all_am = torch.cat(pol_masks_list, dim=0)
        all_pi = torch.cat(pol_pi_list, dim=0)

        def _pol_nll(scale: float) -> float:
            scaled = (all_lg * scale).masked_fill(~all_am, -1e9)
            logp = F.log_softmax(scaled, dim=-1)
            ce = -(all_pi * torch.where(all_am, logp, torch.zeros_like(logp))).sum(dim=-1)
            return float(ce.mean().item())

        grid = np.linspace(0.85, 1.25, 81)
        s_pol = float(grid[int(np.argmin([_pol_nll(float(s)) for s in grid]))])
        fine = np.linspace(max(0.85, s_pol - 0.01), min(1.25, s_pol + 0.01), 41)
        s_pol = float(fine[int(np.argmin([_pol_nll(float(s)) for s in fine]))])

    s_val = 1.0
    if val_logits_list:
        all_v = torch.cat(val_logits_list, dim=0)
        all_z = torch.cat(val_z_list, dim=0)

        def _val_nll(scale: float) -> float:
            mu = rl_model.hl_gauss_mean(all_v * scale).clamp(1e-6, 1.0 - 1e-6)
            bce = -(all_z * torch.log(mu) + (1.0 - all_z) * torch.log(1.0 - mu))
            return float(bce.mean().item())

        grid_v = np.linspace(0.85, 1.25, 81)
        s_val = float(grid_v[int(np.argmin([_val_nll(float(s)) for s in grid_v]))])
        fine_v = np.linspace(max(0.85, s_val - 0.01), min(1.25, s_val + 0.01), 41)
        s_val = float(fine_v[int(np.argmin([_val_nll(float(s)) for s in fine_v]))])

    out_sd = copy.deepcopy(soup_sd)
    if abs(s_pol - 1.0) > 1e-4:
        if "pol_q_ln.weight" in out_sd and "abias.2.weight" in out_sd:
            out_sd["pol_q_ln.weight"] = (out_sd["pol_q_ln.weight"].float() * s_pol).to(out_sd["pol_q_ln.weight"].dtype)
            out_sd["abias.2.weight"] = (out_sd["abias.2.weight"].float() * s_pol).to(out_sd["abias.2.weight"].dtype)
            if "abias.2.bias" in out_sd:
                out_sd["abias.2.bias"] = (out_sd["abias.2.bias"].float() * s_pol).to(out_sd["abias.2.bias"].dtype)
        elif "pol_q_ln.weight" in out_sd and "abias.weight" in out_sd:
            out_sd["pol_q_ln.weight"] = (out_sd["pol_q_ln.weight"].float() * s_pol).to(out_sd["pol_q_ln.weight"].dtype)
            out_sd["abias.weight"] = (out_sd["abias.weight"].float() * s_pol).to(out_sd["abias.weight"].dtype)
            if "abias.bias" in out_sd:
                out_sd["abias.bias"] = (out_sd["abias.bias"].float() * s_pol).to(out_sd["abias.bias"].dtype)
        elif "query.weight" in out_sd and "abias.weight" in out_sd:
            out_sd["query.weight"] = (out_sd["query.weight"].float() * s_pol).to(out_sd["query.weight"].dtype)
            if "query.bias" in out_sd:
                out_sd["query.bias"] = (out_sd["query.bias"].float() * s_pol).to(out_sd["query.bias"].dtype)
            out_sd["abias.weight"] = (out_sd["abias.weight"].float() * s_pol).to(out_sd["abias.weight"].dtype)
            if "abias.bias" in out_sd:
                out_sd["abias.bias"] = (out_sd["abias.bias"].float() * s_pol).to(out_sd["abias.bias"].dtype)

    if abs(s_val - 1.0) > 1e-4:
        if "val_fc2.weight" in out_sd:
            out_sd["val_fc2.weight"] = (out_sd["val_fc2.weight"].float() * s_val).to(out_sd["val_fc2.weight"].dtype)
            if "val_fc2.bias" in out_sd:
                out_sd["val_fc2.bias"] = (out_sd["val_fc2.bias"].float() * s_val).to(out_sd["val_fc2.bias"].dtype)
        elif "value.weight" in out_sd:
            out_sd["value.weight"] = (out_sd["value.weight"].float() * s_val).to(out_sd["value.weight"].dtype)
            if "value.bias" in out_sd:
                out_sd["value.bias"] = (out_sd["value.bias"].float() * s_val).to(out_sd["value.bias"].dtype)

    tau_pol = 1.0 / s_pol
    tau_val = 1.0 / s_val
    return out_sd, tau_pol, tau_val


def _materialize_calib_batches(round_dirs, buckets, max_samples, batch_size, dev, rl_data):
    ds = rl_data.Data(round_dirs, target_buckets=buckets)
    test_idx = np.flatnonzero((ds.game % 10) == 0)
    if len(test_idx) == 0:
        test_idx = np.arange(min(len(ds.game), max_samples), dtype=np.int64)
    if len(test_idx) > max_samples:
        rng = np.random.default_rng(202608)
        test_idx = np.sort(rng.choice(test_idx, size=max_samples, replace=False))

    batches = []
    for start in range(0, len(test_idx), batch_size):
        sl = test_idx[start : start + batch_size]
        batches.append(ds.batch(sl, dev))
    return batches, int(len(test_idx))


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--name", required=True, help="output soup checkpoint name")
    ap.add_argument("--members", nargs="+", required=True, help="2+ member checkpoint names on HF or local paths")
    ap.add_argument("--models-repo", default="nerijs/playmat-ai-checkpoints")
    ap.add_argument("--dataset-repo", default="nerijs/playmat-ai-selfplay")
    ap.add_argument(
        "--calibrate-rounds",
        nargs="*",
        default=None,
        help="optional self-play round names or local shard directories for Simplex + temperature calibration",
    )
    ap.add_argument("--max-calib-samples", type=int, default=16384)
    ap.add_argument("--calib-batch-size", type=int, default=256)
    ap.add_argument("--outlier-tol", type=float, default=0.025)
    ap.add_argument("--no-fold-cardtext", action="store_true")
    ap.add_argument("--no-temp-calibrate", action="store_true")
    ap.add_argument("--cardtext", default="", help="optional explicit cardtext .npy path")
    ap.add_argument("--work-dir", default="/tmp/playmat_p7soup")
    ap.add_argument("--no-upload", action="store_true")
    args = ap.parse_args()

    all_local_members = all(os.path.isdir(c) for c in args.members)
    tok = os.environ.get("HF_TOKEN")
    if not tok and not args.no_upload:
        sys.exit("SOUP error: HF_TOKEN env var not set")

    work = os.path.abspath(args.work_dir)
    os.makedirs(work, exist_ok=True)

    if not all_local_members:
        from huggingface_hub import snapshot_download

        pats = [
            "code/rl/model.py",
            "code/rl/cardtext.py",
            "code/rl/data.py",
            "cardtext/*",
        ]
        for c in args.members:
            if not os.path.isdir(c):
                pats += [f"checkpoints/{c}/net.pt", f"checkpoints/{c}/arch.json"]
        print(f"SOUP downloading {len(args.members)} members: {args.members}", flush=True)
        snapshot_download(
            repo_id=args.models_repo,
            repo_type="model",
            local_dir=work,
            allow_patterns=pats,
            token=tok,
        )
        rl_dir = os.path.join(work, "code", "rl")
        if os.path.isdir(rl_dir):
            os.makedirs(os.path.join(rl_dir, "data"), exist_ok=True)
            for fn in (
                "cardtext.npy",
                "cardtext_sem.npy",
                "cardtext_v2_4k.npy",
                "cardtext_v2_32k.npy",
                "cardtext_v3_32k.npy",
                "card_registry_32k.txt",
            ):
                src = os.path.join(work, "cardtext", fn)
                dst = os.path.join(rl_dir, "data", fn)
                if os.path.exists(src) and not os.path.exists(dst):
                    os.symlink(src, dst)
            sys.path.insert(0, rl_dir)
        else:
            sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
    else:
        sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

    import data as rl_data
    import model as rl_model

    sds = []
    arch0 = None
    for c in args.members:
        d = c if os.path.isdir(c) else os.path.join(work, "checkpoints", c)
        arch = json.load(open(os.path.join(d, "arch.json")))
        if arch0 is None:
            arch0 = arch
        else:
            assert arch == arch0, f"arch mismatch for {c}: {arch} != {arch0}"
        sds.append(torch.load(os.path.join(d, "net.pt"), map_location="cpu", weights_only=True))

    dev = torch.device("cuda" if torch.cuda.is_available() else "cpu")
    cardtext_path = args.cardtext or None
    fold_ct = not args.no_fold_cardtext

    weights = [1.0 / len(sds)] * len(sds)
    tau_pol, tau_val = 1.0, 1.0
    calib_report = None

    if args.calibrate_rounds:
        round_dirs = []
        hf_rounds = [r for r in args.calibrate_rounds if not os.path.isdir(r)]
        if hf_rounds:
            from huggingface_hub import snapshot_download

            data_work = os.path.join(work, "calib_data")
            os.makedirs(data_work, exist_ok=True)
            snapshot_download(
                repo_id=args.dataset_repo,
                repo_type="dataset",
                local_dir=data_work,
                allow_patterns=[f"data/{r}/*" for r in hf_rounds],
                token=tok,
            )
        for r in args.calibrate_rounds:
            round_dirs.append(r if os.path.isdir(r) else os.path.join(work, "calib_data", "data", r))

        buckets = int(arch0.get("buckets", 32768))
        batches, n_calib = _materialize_calib_batches(
            round_dirs, buckets, args.max_calib_samples, args.calib_batch_size, dev, rl_data
        )
        print(f"SOUP calibrating Simplex weights + temperatures on {n_calib} held-out decisions...", flush=True)
        weights, soup_metrics, member_metrics = optimize_simplex_weights(
            sds,
            arch0,
            batches,
            dev,
            rl_model,
            fold_cardtext=fold_ct,
            cardtext_path=cardtext_path,
            outlier_tol=args.outlier_tol,
        )
        print(f"SOUP optimal Simplex weights: {[round(w, 4) for w in weights]} -> comp={soup_metrics[0]:.5f}", flush=True)

        avg = _weighted_state_dict(sds, weights)
        if fold_ct:
            avg = fold_card_table_into_soup(avg, sds, weights, arch0, rl_model, cardtext_path=cardtext_path)
        if not args.no_temp_calibrate:
            avg, tau_pol, tau_val = calibrate_and_fold_temperatures(
                avg, arch0, batches, dev, rl_model, cardtext_path=cardtext_path
            )
            print(f"SOUP folded temperatures: tau_pol={tau_pol:.4f}, tau_val={tau_val:.4f}", flush=True)
        calib_report = {
            "calibrate_rounds": args.calibrate_rounds,
            "calib_samples": n_calib,
            "weights": weights,
            "tau_pol": tau_pol,
            "tau_val": tau_val,
            "soup_composite": soup_metrics[0],
            "soup_policy_ce": soup_metrics[1],
            "soup_value_ll": soup_metrics[2],
            "soup_belief_ll": soup_metrics[3],
            "member_composites": [m[0] for m in member_metrics],
        }
    else:
        avg = _weighted_state_dict(sds, weights)
        if fold_ct:
            avg = fold_card_table_into_soup(avg, sds, weights, arch0, rl_model, cardtext_path=cardtext_path)

    out_dir = os.path.join(work, "out", args.name)
    os.makedirs(out_dir, exist_ok=True)
    torch.save(avg, os.path.join(out_dir, "net.pt"))
    with open(os.path.join(out_dir, "arch.json"), "w") as f:
        json.dump(arch0, f, indent=2)
    report_obj = {
        "soup_members": args.members,
        "weights": weights,
        "folded_cardtext": fold_ct,
        "tau_pol": tau_pol,
        "tau_val": tau_val,
        "arch": arch0,
    }
    if calib_report is not None:
        report_obj["calibration"] = calib_report
    with open(os.path.join(out_dir, "report.json"), "w") as f:
        json.dump(report_obj, f, indent=2)

    # Sanity-check loading & dummy forward pass
    net = rl_model.load_dir(out_dir, torch.device("cpu"), cardtext_path=cardtext_path).eval()
    B, E, A, P = 2, 8, 4, 6
    rk = int(getattr(net, "rel_k", 3))
    rel_sh = (B, E, rk) if rk > 1 else (B, E)
    b = {
        "glob": torch.zeros(B, net.glob_f),
        "ents": torch.zeros(B, E, net.ent_f),
        "ent_ids": torch.ones(B, E, dtype=torch.long),
        "ent_mask": torch.ones(B, E, dtype=torch.bool),
        "ent_rel_idx": torch.full(rel_sh, 255, dtype=torch.long),
        "ent_rel_type": torch.zeros(rel_sh, dtype=torch.long),
        "acts": torch.zeros(B, A, net.act_f),
        "act_ids": torch.ones(B, A, dtype=torch.long),
        "act_mask": torch.ones(B, A, dtype=torch.bool),
        "act_ent_idx": torch.zeros((B, A), dtype=torch.long),
        "pool": torch.ones(B, P, dtype=torch.long),
    }
    with torch.no_grad():
        if hasattr(net, "forward_with_act_q") and callable(net.forward_with_act_q):
            logits, v, h, aq = net.forward_with_act_q(b)
            assert torch.isfinite(aq).all()
        else:
            logits, v, h = net(b)[:3]
        assert torch.isfinite(logits).all() and torch.isfinite(v).all() and torch.isfinite(h).all()
    print(
        f"SOUP verified {args.name}: {rl_model.params(net)} params, buckets={getattr(net, 'buckets', 4096)}, "
        f"obs=({getattr(net, 'ent_f', 49)}/{getattr(net, 'act_f', 65)}/{getattr(net, 'glob_f', 97)}, rel_k={rk})",
        flush=True,
    )

    if not args.no_upload:
        from huggingface_hub import HfApi

        api = HfApi(token=tok)
        api.upload_folder(
            folder_path=out_dir,
            path_in_repo=f"checkpoints/{args.name}",
            repo_id=args.models_repo,
            repo_type="model",
            commit_message=f"Model Soup: {args.name} ({len(args.members)} members)",
        )
        print(f"SOUP UPLOADED checkpoints/{args.name} OK", flush=True)


if __name__ == "__main__":
    main()
