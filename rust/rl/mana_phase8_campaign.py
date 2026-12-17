#!/usr/bin/env python3
"""Unattended Phase 8 Mana@Home flagship training campaign (`phase8` / `txv3`).

Migrates the Phase 7/8 scaling experiment onto https://mana.deimos.studio so homelab GPUs
(e.g. RTX 4080) and community CPU/GPU volunteers power
`Obs-v6` (`129/81/93`, `32k` vocab, `12`-dim threat) `TxV3` self-play and SPRT promotion gates
at $0 GCP cost:

- Bootstraps Gen 0 directly from verified Phase 7/8 Wave 1 checkpoints (`phase7-final-28m-v5-soup`,
  `p7-w2-txv2-51m`, `phase7-final-51m-v5-soup`) exported as single-file folded `pmpt-v1` bundles
  (`< 120 MB`, zero external cardtext needed on workers).
- Publishes dual-track `Obs-v6` (`obs=6`) rounds on `constructed-train-1200`:
  * GPU track (`selfplay-gpu`, `strict=False`, `512` iters, `vloss=16`, `+act_q_fpu=1`, `+prog_worlds=1`)
    running `TxV2`/`TxV3` (`34M`/`40M`/`55M`/`85M`) on NVIDIA/MPS GPUs.
  * CPU companion track (`selfplay`, `strict=True`, `192` iters) running a fast CPU-native `.pmnet`
    anchor (`p6pre-5m-carddrop` or `phase6-final-5m-v4-soup`) so CPU-only volunteers also produce
    verified `Obs-v6` games and run deterministic answer-log `Verify` replays for GPU units.
- Trains `txv3-40m` (default for 16 GB GPUs such as RTX 4080) or `txv3-85m` (`>= 22 GB` GPUs) with
  fixed `cardtext_v3_32k.npy` (`1152d`), `belief_bias`, 16-byte aligned buckets, GradCache, Muon,
  and EMA, then runs GPU Archbench (`host@s6 = 1000`) + GPU SPRT promotion gates on Mana@Home.
- Automatically archives every accepted round to Hugging Face (`nerijs/playmat-ai-selfplay`) and
  purges R2 intake so R2 storage stays bounded indefinitely.
"""

import argparse
import json
import math
import os
import pathlib
import shutil
import subprocess
import sys
import time
import traceback

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.abspath(os.path.join(HERE, "../.."))
sys.path.insert(0, HERE)

import model as model_mod  # noqa: E402
import swarm  # noqa: E402
import phase8_eval
import phase8_league
import phase8_league_report


def log(msg):
    ts = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())
    print(f"[{ts}] PHASE8-MANA {msg}", flush=True)


def save_state(path, state):
    tmp = str(path) + ".tmp"
    with open(tmp, "w", encoding="utf-8") as f:
        json.dump(state, f, indent=2, sort_keys=True)
    os.replace(tmp, path)


def load_state(path):
    if os.path.exists(path):
        with open(path, encoding="utf-8-sig") as f:
            return json.load(f)
    return None


def resolve_hf_token():
    tok = os.environ.get("HF_TOKEN")
    if tok:
        return tok.strip()
    for p in (
        os.path.join(REPO, ".env"),
        os.path.expanduser("~/.cache/huggingface/token"),
    ):
        if os.path.exists(p):
            for line in open(p, encoding="utf-8", errors="ignore"):
                s = line.strip()
                if s.startswith("HF_TOKEN="):
                    return s.split("=", 1)[1].strip().strip('"').strip("'")
                if p.endswith("token") and s:
                    return s
    return None


def search_gpu_common(vloss=16, act_q_fpu=1, dyn_iters=0):
    s = (
        f"+hide=1+samples=8+cpuct=1000+leaf_blend=1000+gumbel_root=1+multi_tree=1"
        f"+mulligan_net=1+width=24+consider=16+extra_turns=2+belief_ms=1"
        f"+fpu_vnode=1+solver=1+vloss={int(vloss)}+threat_w=500+playout=2+prog_worlds=1"
    )
    if int(act_q_fpu) > 0:
        s += "+act_q_fpu=1"
    if int(dyn_iters) > 0:
        s += "+dyn_iters=1"
    return s


def search_cpu_common():
    return (
        "+hide=1+samples=6+cpuct=1000+leaf_blend=1000+gumbel_root=1+multi_tree=1"
        "+mulligan_net=1+width=20+consider=14+extra_turns=2+belief_ms=1"
        "+fpu_vnode=1+solver=1+threat_w=500+playout=2+prog_worlds=1+forced_k=200"
    )


def ensure_bootstrap_assets(args):
    """Downloads Phase 7/8 Wave 1 checkpoints, cardtext_v3_32k.npy, and optional seed rounds from HF,
    and exports single-file `pmpt-v1` bundles for Mana@Home GPU workers."""
    boot_dir = os.path.join(args.work_dir, "bootstrap")
    os.makedirs(boot_dir, exist_ok=True)
    ct_dir = os.path.join(boot_dir, "cardtext")
    os.makedirs(ct_dir, exist_ok=True)
    ckpts_dir = os.path.join(boot_dir, "checkpoints")
    os.makedirs(ckpts_dir, exist_ok=True)

    need_ckpts = [
        args.init_ckpt,
        args.sib_ckpt,
        args.anc_ckpt,
    ]
    if args.cpu_units > 0 and args.cpu_ckpt:
        need_ckpts.append(args.cpu_ckpt)
    need_ckpts = [c for c in dict.fromkeys(need_ckpts) if c]

    missing_ct = not os.path.exists(os.path.join(ct_dir, "cardtext_v3_32k.npy"))
    missing_ckpt = any(not os.path.exists(os.path.join(ckpts_dir, c, "arch.json")) for c in need_ckpts)
    if missing_ct or missing_ckpt:
        from huggingface_hub import snapshot_download

        tok = resolve_hf_token()
        patterns = [
            "cardtext/cardtext_v3_32k.npy",
            "cardtext/cardtext_v3_4k.npy",
            "cardtext/cardtext_v2_32k.npy",
            "cardtext/cardtext_v2_4k.npy",
            "cardtext/cardtext_sem.npy",
            "cardtext/card_registry_32k.txt",
        ] + [f"checkpoints/{c}/*" for c in need_ckpts]
        log(f"Downloading Phase 8 bootstrap assets from {args.models_repo} ({need_ckpts})...")
        snapshot_download(
            repo_id=args.models_repo,
            repo_type="model",
            local_dir=boot_dir,
            allow_patterns=patterns,
            token=tok,
        )

    # Ensure cardtext symlinks/copies exist in rust/rl/data so cardtext._resolve_cardtext_path finds them immediately
    rl_data = os.path.join(HERE, "data")
    os.makedirs(rl_data, exist_ok=True)
    for fn in (
        "cardtext_v3_32k.npy",
        "cardtext_v3_4k.npy",
        "cardtext_v2_32k.npy",
        "cardtext_v2_4k.npy",
        "cardtext_sem.npy",
        "card_registry_32k.txt",
    ):
        src = os.path.join(ct_dir, fn)
        dst = os.path.join(rl_data, fn)
        if os.path.exists(src) and not os.path.exists(dst):
            try:
                os.symlink(src, dst)
            except OSError:
                shutil.copy2(src, dst)

    bundles = {}
    for c in [args.init_ckpt, args.sib_ckpt, args.anc_ckpt]:
        if not c:
            continue
        cdir = os.path.join(ckpts_dir, c)
        bpath = os.path.join(cdir, "bundle.pmnet")
        if not os.path.exists(bpath):
            log(f"Exporting single-file pmpt-v1 bundle for {c} -> {bpath}")
            net = model_mod.load_dir(cdir, "cpu")
            model_mod.export_bundle(net, bpath, meta={"source": c, "project": args.project, "run": args.run})
            sz_mb = os.path.getsize(bpath) / (1024 * 1024)
            log(f"Exported {c} bundle ({sz_mb:.1f} MB)")
        bundles[c] = (cdir, bpath)

    cpu_pmnet = None
    if args.cpu_units > 0 and args.cpu_ckpt:
        cdir = os.path.join(ckpts_dir, args.cpu_ckpt)
        cand_pm = os.path.join(cdir, "net.pmnet")
        if not os.path.exists(cand_pm):
            log(f"Exporting CPU .pmnet for {args.cpu_ckpt} -> {cand_pm}")
            net = model_mod.load_dir(cdir, "cpu")
            model_mod.export(net, cand_pm, meta={"source": args.cpu_ckpt, "project": args.project})
        cpu_pmnet = cand_pm

    # Optional seed rounds from HF dataset so Gen 1 training starts with rich recent Obs-v5/v6 data immediately
    seed_dirs = []
    if args.seed_rounds:
        seed_root = os.path.join(args.work_dir, "seed_data")
        os.makedirs(seed_root, exist_ok=True)
        need_seed = [r for r in args.seed_rounds if not os.path.isdir(os.path.join(seed_root, "data", r))]
        if need_seed:
            from huggingface_hub import snapshot_download

            tok = resolve_hf_token()
            log(f"Downloading {len(need_seed)} seed rounds from {args.hf_dataset or 'nerijs/playmat-ai-selfplay'}...")
            snapshot_download(
                repo_id=args.hf_dataset or "nerijs/playmat-ai-selfplay",
                repo_type="dataset",
                local_dir=seed_root,
                allow_patterns=[f"data/{r}/*" for r in need_seed],
                token=tok,
            )
        for r in args.seed_rounds:
            p = os.path.join(seed_root, "data", r)
            if os.path.isdir(p):
                seed_dirs.append(p)

    ct_v3 = os.path.join(ct_dir, "cardtext_v3_32k.npy")
    return bundles, cpu_pmnet, ct_v3, seed_dirs


def make_phase8_selfplay_units(
    client,
    project,
    run_name,
    rnd,
    best_bundle,
    ancestors,
    cpu_pmnet,
    train_suite_dir,
    gpu_units,
    cpu_units,
    unit_games,
    gpu_iters,
    cpu_iters,
    fast_iters,
    keep,
    vloss,
    act_q_fpu,
    dyn_iters,
    seed_base,
    latest_bundle=None,
    hardening_suite_dir=None,
    hardening_frac=0.40,
    hardening_seed_base=None,
    obs=6,
    weaknesses=None,
):
    nets = {}
    gsc = search_gpu_common(vloss=vloss, act_q_fpu=act_q_fpu, dyn_iters=dyn_iters)
    opp_gpu_iters = max(256, gpu_iters // 2)
    best_learner = swarm.swarm_spec(
        f"cfg:policy=ismcts+net={best_bundle}+iters={gpu_iters}{gsc}+forced_k=200+temp=1000+temp_turn=12",
        client,
        nets,
    )
    has_distinct_latest = bool(
        latest_bundle
        and os.path.exists(latest_bundle)
        and os.path.abspath(latest_bundle) != os.path.abspath(best_bundle)
    )
    valid_ancs = [
        a
        for a in ancestors[-3:]
        if a
        and os.path.exists(a)
        and os.path.abspath(a) != os.path.abspath(best_bundle)
        and (not has_distinct_latest or os.path.abspath(a) != os.path.abspath(latest_bundle))
    ]

    suite_broad, suite_broad_sha = swarm.suite_pin(train_suite_dir)
    n_hard = 0
    suite_hard, suite_hard_sha = suite_broad, suite_broad_sha
    if hardening_suite_dir and os.path.isdir(hardening_suite_dir) and float(hardening_frac) > 0.0 and gpu_units >= 2:
        suite_hard, suite_hard_sha = swarm.suite_pin(hardening_suite_dir)
        n_hard = max(0, min(gpu_units, int(round(gpu_units * float(hardening_frac)))))
        # Keep hardening count even so interleaved latest/best learners get equal units on both suites
        if n_hard % 2 == 1 and n_hard < gpu_units:
            n_hard += 1
    n_broad = gpu_units - n_hard
    broad_cursor = int(seed_base)
    hard_cursor = int(hardening_seed_base if hardening_seed_base is not None else (40_000_000 + rnd * 100_000))

    units = []
    fast_spec = f"ismcts:{fast_iters}" if fast_iters > 0 else None

    if has_distinct_latest and gpu_units >= 2:
        cand_learner = swarm.swarm_spec(
            f"cfg:policy=ismcts+net={latest_bundle}+iters={gpu_iters}{gsc}+forced_k=200+temp=1000+temp_turn=12",
            client,
            nets,
        )
        best_opp = swarm.swarm_spec(
            f"cfg:policy=ismcts+net={best_bundle}+iters={opp_gpu_iters}{gsc}+temp=750+temp_turn=12",
            client,
            nets,
        )
        cand_opp = swarm.swarm_spec(
            f"cfg:policy=ismcts+net={latest_bundle}+iters={opp_gpu_iters}{gsc}+temp=750+temp_turn=12",
            client,
            nets,
        )
        cand_opps = [{"config": "self", "weight": 3}, {"config": best_opp, "weight": 3}]
        best_opps = [{"config": "self", "weight": 3}, {"config": cand_opp, "weight": 3}]
        if valid_ancs:
            anc1 = swarm.swarm_spec(
                f"cfg:policy=ismcts+net={valid_ancs[-1]}+iters={opp_gpu_iters}{gsc}+temp=750+temp_turn=12",
                client,
                nets,
            )
            cand_opps.append({"config": anc1, "weight": 2})
            best_opps.append({"config": anc1, "weight": 2})
            if len(valid_ancs) >= 2:
                anc2 = swarm.swarm_spec(
                    f"cfg:policy=ismcts+net={valid_ancs[-2]}+iters={opp_gpu_iters}{gsc}+temp=750+temp_turn=12",
                    client,
                    nets,
                )
                cand_opps.append({"config": anc2, "weight": 1})
                best_opps.append({"config": anc2, "weight": 1})
        cand_opps.append({"config": "host@s6", "weight": 1})
        best_opps.append({"config": "host@s6", "weight": 1})
        cand_refs = swarm.net_refs(client, cand_learner, [o["config"] for o in cand_opps], nets)
        best_refs = swarm.net_refs(client, best_learner, [o["config"] for o in best_opps], nets)
        for i in range(gpu_units):
            use_cand = (i % 2) == 0
            is_hard = i >= n_broad
            u_suite = suite_hard if is_hard else suite_broad
            u_sha = suite_hard_sha if is_hard else suite_broad_sha
            if is_hard:
                u_seed = hard_cursor
                hard_cursor += unit_games
            else:
                u_seed = broad_cursor
                broad_cursor += unit_games
            units.append({
                "protocol": swarm.PROTOCOL,
                "id": f"{project}-{run_name}-r{rnd}-gpu{i:03d}",
                "project": project,
                "run": run_name,
                "round": rnd,
                "kind": "selfplay-gpu",
                "pins": {"builds": [], "obs": obs, "suite": u_suite, "suite_sha256": u_sha, "strict": False, "gpu": True},
                "nets": cand_refs if use_cand else best_refs,
                "learner": cand_learner if use_cand else best_learner,
                "opponents": cand_opps if use_cand else best_opps,
                "seed": u_seed,
                "games": unit_games,
                "keep": keep,
                "fast": fast_spec,
                "deadline": 0,
                "cost": 2.5,
            })
    else:
        gpu_opps = [{"config": "self", "weight": 6}]
        if valid_ancs:
            anc1 = swarm.swarm_spec(
                f"cfg:policy=ismcts+net={valid_ancs[-1]}+iters={opp_gpu_iters}{gsc}+temp=750+temp_turn=12",
                client,
                nets,
            )
            gpu_opps.append({"config": anc1, "weight": 2})
            if len(valid_ancs) >= 2:
                anc2 = swarm.swarm_spec(
                    f"cfg:policy=ismcts+net={valid_ancs[-2]}+iters={opp_gpu_iters}{gsc}+temp=750+temp_turn=12",
                    client,
                    nets,
                )
                gpu_opps.append({"config": anc2, "weight": 1})
        gpu_opps.append({"config": "host@s6", "weight": 1})
        gpu_refs = swarm.net_refs(client, best_learner, [o["config"] for o in gpu_opps], nets)
        for i in range(gpu_units):
            is_hard = i >= n_broad
            u_suite = suite_hard if is_hard else suite_broad
            u_sha = suite_hard_sha if is_hard else suite_broad_sha
            if is_hard:
                u_seed = hard_cursor
                hard_cursor += unit_games
            else:
                u_seed = broad_cursor
                broad_cursor += unit_games
            units.append({
                "protocol": swarm.PROTOCOL,
                "id": f"{project}-{run_name}-r{rnd}-gpu{i:03d}",
                "project": project,
                "run": run_name,
                "round": rnd,
                "kind": "selfplay-gpu",
                "pins": {"builds": [], "obs": obs, "suite": u_suite, "suite_sha256": u_sha, "strict": False, "gpu": True},
                "nets": gpu_refs,
                "learner": best_learner,
                "opponents": gpu_opps,
                "seed": u_seed,
                "games": unit_games,
                "keep": keep,
                "fast": fast_spec,
                "deadline": 0,
                "cost": 2.5,
            })

    if weaknesses:
        applied = phase8_league.allocate(client, units, weaknesses, phase8_league_report.network(best_learner),
                                         nets, opp_gpu_iters, gsc)
        for suite in applied:
            pick = weaknesses[suite]
            log(f"League {suite} historical slot -> {pick['sha'][:12]} ({pick['pairs']} pairs, {pick['mean']:.1%})")

    deal_cursor = broad_cursor
    suite, suite_sha = suite_broad, suite_broad_sha

    if cpu_units > 0 and cpu_pmnet and os.path.exists(cpu_pmnet):
        csc = search_cpu_common()
        cpu_learner = swarm.swarm_spec(
            f"cfg:policy=ismcts+net={cpu_pmnet}+iters={cpu_iters}{csc}+temp=1000+temp_turn=10",
            client,
            nets,
        )
        cpu_opps = [
            {"config": "self", "weight": 5},
            {"config": "host@s6", "weight": 2},
        ]
        cpu_refs = swarm.net_refs(client, cpu_learner, [o["config"] for o in cpu_opps], nets)
        cpu_fast = f"ismcts:{min(48, fast_iters)}" if fast_iters > 0 else None
        for i in range(cpu_units):
            units.append({
                "protocol": swarm.PROTOCOL,
                "id": f"{project}-{run_name}-r{rnd}-cpu{i:03d}",
                "project": project,
                "run": run_name,
                "round": rnd,
                "kind": "selfplay",
                "pins": {"builds": [], "obs": obs, "suite": suite, "suite_sha256": suite_sha, "strict": True},
                "nets": cpu_refs,
                "learner": cpu_learner,
                "opponents": cpu_opps,
                "seed": deal_cursor,
                "games": unit_games,
                "keep": keep,
                "fast": cpu_fast,
                "deadline": 0,
                "cost": 1.0,
            })
            deal_cursor += unit_games

    return units


def publish_gpu_bench(
    client,
    project,
    run_name,
    gen,
    bundle_path,
    label,
    eval_suite_dir,
    games,
    unit_games,
    iters,
    vloss,
    act_q_fpu,
    seed_base,
    obs=6,
):
    nets = {}
    gsc = search_gpu_common(vloss=vloss, act_q_fpu=act_q_fpu, dyn_iters=0)
    learner = swarm.swarm_spec(
        f"cfg:policy=ismcts+net={bundle_path}+iters={iters}{gsc}+temp=0",
        client,
        nets,
    )
    sha = swarm.sha256_file(bundle_path)
    refs = swarm.net_refs(client, learner, ["host@s6"], nets)
    suite, suite_sha = swarm.suite_pin(eval_suite_dir)
    units = []
    for i, start in enumerate(range(0, games, unit_games)):
        units.append({
            "protocol": swarm.PROTOCOL,
            "id": f"{project}-{run_name}-bench-g{gen}-u{i:03d}",
            "project": f"{project}-bench",
            "run": run_name,
            "round": gen,
            "kind": "bench",
            "pins": {"builds": [], "obs": obs, "suite": suite, "suite_sha256": suite_sha, "strict": False, "gpu": True},
            "nets": refs,
            "learner": learner,
            "opponents": [{"config": "host@s6", "weight": 1}],
            "seed": seed_base + start,
            "games": min(unit_games, games - start),
            "keep": 0,
            "fast": None,
            "deadline": 0,
            "cost": 1.5 * min(unit_games, games - start) / 20,
        })
    return client.call("POST", "/bench", {
        "project": f"{project}-bench",
        "run": run_name,
        "round": gen,
        "priority": 45,
        "net_sha": sha,
        "net_label": label,
        "anchor_elo": 1000.0,
        "units": units,
    })


def publish_gpu_sprt_gate(
    client,
    project,
    run_name,
    gen,
    cand_bundle,
    cand_label,
    base_bundle,
    base_label,
    eval_suite_dir,
    games,
    unit_games,
    iters,
    vloss,
    act_q_fpu,
    seed_base,
    elo0=0.0,
    elo1=18.0,
    alpha=0.10,
    beta=0.10,
    max_share=1.0,
    obs=6,
):
    nets = {}
    gsc = search_gpu_common(vloss=vloss, act_q_fpu=act_q_fpu, dyn_iters=0)
    learner = swarm.swarm_spec(
        f"cfg:policy=ismcts+net={cand_bundle}+iters={iters}{gsc}+temp=0",
        client,
        nets,
    )
    opponent = swarm.swarm_spec(
        f"cfg:policy=ismcts+net={base_bundle}+iters={iters}{gsc}+temp=0",
        client,
        nets,
    )
    cand_sha = swarm.sha256_file(cand_bundle)
    base_sha = swarm.sha256_file(base_bundle)
    refs = swarm.net_refs(client, learner, [opponent], nets)
    suite, suite_sha = swarm.suite_pin(eval_suite_dir)
    units = []
    for i, start in enumerate(range(0, games, unit_games)):
        units.append({
            "protocol": swarm.PROTOCOL,
            "id": f"{project}-{run_name}-gate-g{gen}-u{i:03d}",
            "project": f"{project}-gate",
            "run": run_name,
            "round": gen,
            "kind": "match",
            "pins": {"builds": [], "obs": obs, "suite": suite, "suite_sha256": suite_sha, "strict": False, "gpu": True},
            "nets": refs,
            "learner": learner,
            "opponents": [{"config": opponent, "weight": 1}],
            "seed": seed_base + start,
            "games": min(unit_games, games - start),
            "keep": 0,
            "fast": None,
            "deadline": 0,
            "cost": 2.0 * min(unit_games, games - start) / 20,
        })
    return client.call("POST", "/gates", {
        "project": f"{project}-gate",
        "run": run_name,
        "round": gen,
        "priority": 45,
        "candidate_sha": cand_sha,
        "candidate_label": cand_label,
        "baseline_sha": base_sha,
        "baseline_label": base_label,
        "sprt": {
            "elo0": elo0,
            "elo1": elo1,
            "alpha": alpha,
            "beta": beta,
            "max_share": max_share,
            "auto_promote": True,
        },
        "units": units,
    })


def blend_checkpoint_ema(cand_dir, parent_dir, parent_weight, cardtext_v3_path):
    """Blends `cand_dir` weights with compatible `parent_dir` weights (`(1 - w) * cand + w * parent`)
    for cross-generation SWA/EMA variance reduction."""
    if parent_weight <= 0.0 or not parent_dir or os.path.abspath(cand_dir) == os.path.abspath(parent_dir):
        return False
    ca_f = os.path.join(cand_dir, "arch.json")
    pa_f = os.path.join(parent_dir, "arch.json")
    if not (os.path.exists(ca_f) and os.path.exists(pa_f)):
        return False
    ca = json.load(open(ca_f, encoding="utf-8"))
    pa = json.load(open(pa_f, encoding="utf-8"))
    if ca != pa:
        return False
    import torch

    c_pt = os.path.join(cand_dir, "net.pt") if os.path.exists(os.path.join(cand_dir, "net.pt")) else os.path.join(cand_dir, "model.pt")
    p_pt = os.path.join(parent_dir, "net.pt") if os.path.exists(os.path.join(parent_dir, "net.pt")) else os.path.join(parent_dir, "model.pt")
    if not (os.path.exists(c_pt) and os.path.exists(p_pt)):
        return False
    csd = torch.load(c_pt, map_location="cpu")
    psd = torch.load(p_pt, map_location="cpu")
    w = float(parent_weight)
    for k, v in csd.items():
        if k in psd and v.shape == psd[k].shape and v.is_floating_point() and k != "emb.text":
            csd[k] = ((1.0 - w) * v.float() + w * psd[k].float()).to(v.dtype)
    tmp_pt = c_pt + ".blend_tmp"
    torch.save(csd, tmp_pt)
    os.replace(tmp_pt, c_pt)
    log(f"Applied cross-generation weight EMA: {1.0 - w:.2f} * {os.path.basename(cand_dir)} + {w:.2f} * {os.path.basename(parent_dir)}")
    return True


def trajectory_parents(root, candidate, arch, limit):
    """Only follow verified training parents. Never jump a rollback or a soup boundary."""
    parents = []
    current = pathlib.Path(candidate)
    for _ in range(limit):
        record = load_state(current / "lineage.json")
        if not record:
            break
        name = record["parent"]
        if not name.startswith("r") or not name[1:].isdigit():
            break
        prev = pathlib.Path(root) / name
        if (prev == current or str(prev) in parents or (prev / "QUARANTINED").exists()
                or load_state(prev / "arch.json") != arch or not (prev / "net.pt").exists()
                or swarm.sha256_file(prev / "net.pt") != record["parent_sha256"]):
            break
        parents.append(str(prev))
        current = prev
    return parents


def build_trajectory_soup(work_dir, gen, cand_dir, cardtext_v3_path, arch_name, project, run_name, soup_k=3):
    """Builds a k-checkpoint recency-weighted trajectory soup (`[0.20, 0.30, 0.50]` for k=3,
    `[0.35, 0.65]` for k=2) over recent clean compatible TxV3 checkpoints before Bench/Gate evaluation."""
    if int(soup_k) <= 1 or not cand_dir or not os.path.isdir(cand_dir):
        return cand_dir, os.path.join(cand_dir, "bundle.pmnet")
    ca_f = os.path.join(cand_dir, "arch.json")
    if not os.path.exists(ca_f):
        return cand_dir, os.path.join(cand_dir, "bundle.pmnet")
    target_arch = json.load(open(ca_f, encoding="utf-8"))
    ckpts_root = os.path.join(work_dir, "checkpoints")
    eligible = trajectory_parents(ckpts_root, cand_dir, target_arch, int(soup_k)-1)
    if not eligible:
        return cand_dir, os.path.join(cand_dir, "bundle.pmnet")

    # Chronological order: oldest -> newest (`cand_dir` last with largest weight)
    dirs = list(reversed(eligible)) + [cand_dir]
    if len(dirs) == 2:
        weights = [0.35, 0.65]
    elif len(dirs) == 3:
        weights = [0.20, 0.30, 0.50]
    else:
        raw_w = [float(i + 1) for i in range(len(dirs))]
        s_w = sum(raw_w)
        weights = [w / s_w for w in raw_w]

    import torch

    sds = []
    for d in dirs:
        pt = os.path.join(d, "net.pt") if os.path.exists(os.path.join(d, "net.pt")) else os.path.join(d, "model.pt")
        sds.append(torch.load(pt, map_location="cpu"))

    out_sd = {}
    ref_sd = sds[-1]
    for k, v in ref_sd.items():
        if v.is_floating_point() and k != "emb.text" and all(k in sd and sd[k].shape == v.shape for sd in sds):
            acc = torch.zeros_like(v, dtype=torch.float32)
            for w, sd in zip(weights, sds):
                acc.add_(sd[k].float(), alpha=float(w))
            out_sd[k] = acc.to(v.dtype)
        else:
            out_sd[k] = v

    soup_dir = os.path.join(ckpts_root, f"r{gen}_soup")
    os.makedirs(soup_dir, exist_ok=True)
    shutil.copy2(ca_f, os.path.join(soup_dir, "arch.json"))
    torch.save(out_sd, os.path.join(soup_dir, "net.pt"))
    soup_bundle = os.path.join(soup_dir, "bundle.pmnet")
    net = model_mod.load_dir(soup_dir, "cpu", cardtext_path=cardtext_v3_path)
    recipe = [{"ckpt": os.path.basename(d), "weight": round(w, 4)} for d, w in zip(dirs, weights)]
    with open(os.path.join(soup_dir, "soup_meta.json"), "w", encoding="utf-8") as f:
        json.dump({"gen": gen, "recipe": recipe}, f, indent=2)
    model_mod.export_bundle(
        net,
        soup_bundle,
        meta={"arch": arch_name, "project": project, "run": run_name, "soup": recipe},
    )
    recipe_str = " + ".join(f"{w:.2f}*{os.path.basename(d)}" for d, w in zip(dirs, weights))
    log(f"Built trajectory checkpoint soup -> {soup_dir} ({recipe_str})")
    return soup_dir, soup_bundle


def filter_pulled_units_by_entropy(out_dir, manifests, max_unit_entropy=0.85):
    """Drops any pulled unit shard from `out_dir` whose mean recorded `policy_entropy` exceeds
    `max_unit_entropy` (defense-in-depth against stale volunteer workers with dropped inference sockets)."""
    clean = {}
    for uid, m in manifests.items():
        ents = [
            float(g["policy_entropy"])
            for g in m.get("games", [])
            if g.get("policy_entropy") is not None
        ]
        mean_ent = (sum(ents) / len(ents)) if ents else 0.0
        if len(ents) >= 4 and mean_ent >= float(max_unit_entropy):
            removed_files = 0
            prefix = f"{uid}-"
            for fn in list(os.listdir(out_dir)):
                if fn.startswith(prefix):
                    try:
                        os.remove(os.path.join(out_dir, fn))
                        removed_files += 1
                    except OSError:
                        pass
            log(
                f"QUARANTINED poisoned unit {uid} (mean policy_entropy={mean_ent:.3f} >= {max_unit_entropy:.2f}; "
                f"deleted {removed_files} shard files)"
            )
        else:
            clean[uid] = m
    return clean


def _in_full_power_window(spec):
    if not spec or "-" not in spec:
        return True
    try:
        s_raw, e_raw = spec.strip().split("-", 1)
        start, end = int(s_raw.strip()), int(e_raw.strip()) % 24
    except ValueError:
        return True
    if not (0 <= start <= 23 and 0 <= end <= 23 and start != end):
        return True
    hour = time.localtime().tm_hour
    return (start <= hour < end) if start < end else (hour >= start or hour < end)


def scheduled_unit_games(args):
    if args.full_power_hours and not _in_full_power_window(args.full_power_hours):
        return min(args.unit_games, args.day_unit_games)
    return args.unit_games


def split_units(units, size):
    """Subdivide after assigning learners, so the modulo-20 holdout sees both learners."""
    if size <= 0 or size % 2:
        raise ValueError("Use even unit sizes")
    for unit in units:
        games = unit["games"]
        if unit["seed"] % 2 or games % 2:
            raise ValueError("Invalid deal pair boundary")
        if games <= size:
            yield unit
            continue
        for start in range(0, games, size):
            n = min(size, games-start)
            yield dict(unit, id=f"{unit['id']}-p{start // size}", games=n, seed=unit["seed"]+start,
                       cost=unit["cost"] * n / games)


def confirmed_promotion(client, gate, state):
    """Trainer has no admin privileges. Trust only an acknowledged coordinator promotion."""
    if (gate["candidate_sha"] != swarm.sha256_file(state["cand_bundle"])
            or gate["baseline_sha"] != state["best_sha"] or gate["id"] != state["active_gate_id"]):
        raise RuntimeError("Gate identity mismatch. Refusing to advance.")
    if gate["status"] != "promoted" or gate.get("held"):
        return False
    champion = [n["sha256"] for n in client.call("GET", "/networks") if n["status"] == "promoted"]
    if champion != [gate["candidate_sha"]]:
        raise RuntimeError("Promoted gate and coordinator champion disagree. Retrying.")
    return True


def _set_self_priority(day_low):
    if os.name == "nt":
        try:
            import ctypes
            cls = 0x00000040 if day_low else 0x00004000
            ctypes.windll.kernel32.SetPriorityClass(ctypes.windll.kernel32.GetCurrentProcess(), cls)
        except Exception:
            pass


def train_phase8_candidate(args, init_dir, data_dirs, out_dir, cardtext_v3_path, is_first_upgrade=False, off_policy=False):
    os.makedirs(out_dir, exist_ok=True)
    day_low = args.low_power or (bool(args.full_power_hours) and not _in_full_power_window(args.full_power_hours))
    _set_self_priority(day_low)
    eff_accum = max(8, int(args.grad_accum)) if day_low else int(args.grad_accum)
    eff_gpu_gb = 0.0 if day_low else float(args.gpu_data_gb)
    eff_stage = min(90_000, int(args.stage_chunk)) if day_low else int(args.stage_chunk)
    eff_opt_pol = "0.0" if off_policy else "0.10"
    # Count recent Phase 8 rounds (outside seed_data) so historical Phase 6/7 seed rounds always get pol_old_weight
    n_p8_dirs = sum(1 for d in data_dirs if "seed_data" not in os.path.normpath(d).split(os.sep))
    eff_pol_recent = max(1, min(len(data_dirs), n_p8_dirs if n_p8_dirs > 0 else args.policy_recent, args.policy_recent))
    cmd = [
        sys.executable,
        "-u",
        os.path.join(HERE, "train.py"),
        "--init", init_dir,
        "--out", out_dir,
        "--cardtext", cardtext_v3_path,
        "--buckets", "32768",
        "--epochs", str(args.epochs),
        "--bs", str(args.bs),
        "--grad-accum", str(eff_accum),
        "--grad-ckpt", str(args.grad_ckpt),
        "--bucket-batch", "1",
        "--opt", "muon",
        "--muon-lr", str(args.muon_lr),
        "--lr", str(args.lr),
        "--nodc-lr-mult", "1.5",
        "--drop", str(args.drop),
        "--val-drop", str(args.val_drop),
        "--val-trunk-scale", str(args.val_trunk_scale),
        "--unfreeze-pool",
        "--card-id-drop", str(args.card_id_drop),
        "--no-critic",
        "--val-bins", "51",
        "--val-prob", str(args.val_prob),
        "--val-wd", str(args.val_wd),
        "--q-mix", str(args.q_mix),
        "--td-lambda", str(args.td_lambda),
        "--aux-weight", "0.15",
        "--act-q-weight", "0.35",
        "--pruned-q-margin", "0.03",
        "--pruned-q-weight", str(args.pruned_q_weight),
        "--threat-weight", "0.15",
        "--opt-pol-weight", eff_opt_pol,
        "--recency-decay", "0.94",
        "--policy-recent", str(eff_pol_recent),
        "--recent-repeat", "2" if args.replay_mode == "control" else "1",
        "--seed", str(args.training_seed),
        "--pol-old-weight", str(args.pol_old_weight),
        "--ema", str(args.ema),
        "--no-refit-value",
        "--gpu-data-gb", str(eff_gpu_gb),
        "--stage-chunk", str(eff_stage),
        "--samples-per-epoch", str(args.samples_per_epoch),
        "--compact",
    ]
    cmd.append("--balanced-replay" if args.replay_mode == "balanced" else "--legacy-replay-control")
    if day_low:
        cmd += ["--low-priority", "--vram-frac", "0.45", "--micro-sleep-ms", "25.0"]
    else:
        cmd += ["--vram-frac", "0.74", "--micro-sleep-ms", "0.0"]
    if args.compile_train:
        cmd.append("--compile")
    if is_first_upgrade:
        cmd += ["--upgrade-arch", args.arch, "--upgrade-obsv6", "--upgrade-buckets", "32768"]
    if args.oracle_dir and os.path.isdir(args.oracle_dir) and args.oracle_mix > 0.0:
        cmd += ["--oracle-dir", args.oracle_dir, "--oracle-mix", str(args.oracle_mix)]
        if args.teacher_no_hid:
            cmd.append("--teacher-no-hid")
        if args.oracle_cache_dir:
            cmd += ["--oracle-cache-dir", args.oracle_cache_dir]
    for d in data_dirs:
        cmd += ["--data", d]

    mode_tag = "DAY-LOW-PRIO (IDLE, m_bs=256, sleep=25ms)" if day_low else "NIGHT-FULL-POWER"
    log(
        f"Training Phase 8 candidate [{mode_tag}] ({args.arch}, Obs-v6, 32k, policy_recent={eff_pol_recent}/{len(data_dirs)}, "
        f"samples={args.samples_per_epoch}, muon_lr={args.muon_lr}, lr={args.lr}, ema={args.ema}, ckpt_ema={args.ckpt_ema}, "
        f"td_lambda={args.td_lambda}, q_mix={args.q_mix}, pruned_q_w={args.pruned_q_weight}) -> {out_dir}"
    )
    run_kw = {"cwd": HERE, "check": True}
    if os.name == "nt":
        run_kw["creationflags"] = 0x08000040 if day_low else 0x08004000
    subprocess.run(cmd, **run_kw)

    # Validate finite metrics before overwriting checkpoint / advancing latest_dir
    rep_p = os.path.join(out_dir, "report.json")
    if not os.path.exists(rep_p):
        raise RuntimeError(f"Training completed without writing {rep_p}")
    rep = json.load(open(rep_p, encoding="utf-8"))
    ev_chk = rep.get("ema_eval") or ((rep.get("epochs") or [{}])[-1])
    for metric in ("policy_ce", "value_logloss"):
        val_m = ev_chk.get(metric)
        if val_m is None or not math.isfinite(float(val_m)):
            raise RuntimeError(f"Non-finite {metric}={val_m} in {rep_p}; refusing to advance checkpoint")

    if not is_first_upgrade and args.ckpt_ema > 0.0:
        blend_checkpoint_ema(out_dir, init_dir, args.ckpt_ema, cardtext_v3_path)

    bundle_path = os.path.join(out_dir, "bundle.pmnet")
    net = model_mod.load_dir(out_dir, "cpu", cardtext_path=cardtext_v3_path)
    model_mod.export_bundle(net, bundle_path, meta={"arch": args.arch, "project": args.project, "run": args.run})
    if not os.path.exists(bundle_path) or os.path.getsize(bundle_path) < 1_000_000:
        raise RuntimeError(f"Exported bundle invalid or truncated: {bundle_path}")
    parent_pt = pathlib.Path(init_dir) / "net.pt"
    if not parent_pt.is_file():
        parent_pt = pathlib.Path(init_dir) / "model.pt"
    save_state(os.path.join(out_dir, "lineage.json"), {
        "parent": os.path.basename(init_dir),
        "parent_sha256": swarm.sha256_file(parent_pt),
        "sampler": args.replay_mode,
    })
    sz_mb = os.path.getsize(bundle_path) / (1024 * 1024)
    log(f"Exported Phase 8 pmpt-v1 bundle -> {bundle_path} ({sz_mb:.1f} MB)")
    return bundle_path


def needs_arch_upgrade(init_dir, target_arch):
    """Returns True whenever init_dir is not already at target_arch + Obs-v6 (129/81/93) + 32k buckets."""
    p = os.path.join(init_dir, "arch.json")
    if not os.path.exists(p):
        return True
    try:
        with open(p, encoding="utf-8") as f:
            a = json.load(f)
    except Exception:
        return True
    want_layers = 12 if target_arch == "txv3-40m" else 16
    want_d = 384 if target_arch == "txv3-40m" else 512
    return (
        a.get("arch") != "txv3"
        or int(a.get("d", 0)) < want_d
        or int(a.get("layers", 0)) < want_layers
        or int(a.get("glob_f", 0)) < 129
        or int(a.get("ent_f", 0)) < 81
        or int(a.get("act_f", 0)) < 93
        or int(a.get("buckets", 0)) < 32768
    )


def wait_round_guarded(client, rid, poll=20, wait_verify=True, stall_cancel_secs=1800, min_done_frac=0.80):
    """Like swarm.wait(), but cancels stranded unleased queued units if >= min_done_frac of the round is
    already accepted and zero progress occurs for stall_cancel_secs (prevents single-GPU host failures
    from stalling an unattended campaign)."""
    last_sig = None
    last_progress = time.time()
    while True:
        st = client.call("GET", f"/rounds/{rid}")
        u = st.get("units", {})
        queued = int(u.get("queued", 0))
        leased = int(u.get("leased", 0))
        accepted = int(u.get("accepted", 0))
        complete = int(u.get("complete", 0))
        vp = int(st.get("verify_pending", 0))
        print(f"SWARM round {rid}: {json.dumps(u, sort_keys=True)}, {st.get('games', 0)} games, verify_pending={vp}", flush=True)
        if queued == 0 and leased == 0 and (not wait_verify or vp == 0):
            return st
        sig = (queued, leased, accepted, complete, vp)
        if sig != last_sig:
            last_sig = sig
            last_progress = time.time()
        total = sum(int(v) for v in u.values())
        if (
            stall_cancel_secs > 0
            and queued > 0
            and leased == 0
            and vp == 0
            and total > 0
            and (accepted + complete) >= max(1, int(total * min_done_frac))
            and (time.time() - last_progress) >= stall_cancel_secs
        ):
            log(
                f"Round #{rid} stalled for {int(time.time() - last_progress)}s with {queued} unleased queued "
                f"units ({accepted + complete}/{total} done); cancelling stranded units"
            )
            client.call(
                "POST",
                f"/rounds/{rid}/cancel",
                {"include_leased": False, "reason": "auto-cancel stranded queued units after stall timeout"},
            )
            last_progress = time.time()
            continue
        time.sleep(poll)


def wait_gate(client, gate_id, poll=30, stall_cancel_secs=43200):
    last_sig = None
    last_progress = time.time()
    gate_stall = max(stall_cancel_secs, 43200) if stall_cancel_secs > 0 else 0
    while True:
        g = client.call("GET", f"/gates/{gate_id}")
        st = g["status"]
        log(
            f"Gate #{gate_id} ({g['candidate_label']}): status={st} "
            f"W/D/L={g['wins']}/{g['draws']}/{g['losses']} elo={g['elo']:+.1f} llr={g['llr']:.2f}"
        )
        if st in ("passed", "failed", "promoted", "rejected", "inconclusive"):
            return g
        rd = client.call("GET", f"/rounds/{g['round_id']}")
        u = rd.get("units", {})
        queued = int(u.get("queued", 0))
        leased = int(u.get("leased", 0))
        vp = int(rd.get("verify_pending", 0))
        if queued == 0 and leased == 0 and vp == 0:
            return client.call("GET", f"/gates/{gate_id}")
        sig = (queued, leased, g["wins"], g["draws"], g["losses"], vp)
        if sig != last_sig:
            last_sig = sig
            last_progress = time.time()
        played = int(g["wins"]) + int(g["draws"]) + int(g["losses"])
        if (
            gate_stall > 0
            and queued > 0
            and leased == 0
            and vp == 0
            and played >= 100
            and (time.time() - last_progress) >= gate_stall
        ):
            log(
                f"Gate #{gate_id} round #{g['round_id']} stalled for {int(time.time() - last_progress)}s "
                f"with {queued} stranded queued units ({played} games played); cancelling stranded units"
            )
            client.call(
                "POST",
                f"/rounds/{g['round_id']}/cancel",
                {"include_leased": False, "reason": "auto-cancel stranded gate units after stall timeout"},
            )
            last_progress = time.time()
            continue
        time.sleep(poll)


def parse_args(argv=None):
    ap = argparse.ArgumentParser(description="Phase 8 Mana@Home Flagship Campaign (phase8 / txv3)")
    ap.add_argument("--coordinator", default=os.environ.get("MANA_COORDINATOR", "https://mana.deimos.studio"))
    ap.add_argument("--token-file", default=os.environ.get("MANA_TOKEN_FILE", os.path.expanduser("~/.config/mana/trainer.token")))
    ap.add_argument("--work-dir", required=True, help="Campaign state, checkpoints, and replay buffer dir")
    ap.add_argument("--repo", default=REPO)
    ap.add_argument("--project", default="phase8")
    ap.add_argument("--run", default="txv3")
    ap.add_argument("--arch", default="txv3-40m", choices=["txv3-40m", "txv3-85m"], help="Target Phase 8 TxV3 size")
    ap.add_argument("--models-repo", default="nerijs/playmat-ai-checkpoints")
    ap.add_argument("--hf-dataset", default="nerijs/playmat-ai-selfplay")
    ap.add_argument("--init-ckpt", default="phase7-final-28m-v5-soup")
    ap.add_argument("--sib-ckpt", default="p7-w2-txv2-51m")
    ap.add_argument("--anc-ckpt", default="phase7-final-51m-v5-soup")
    ap.add_argument("--cpu-ckpt", default="", help="CPU-strict .pmnet companion ('' disables CPU units)")
    ap.add_argument(
        "--seed-rounds",
        nargs="*",
        default=[
            "phase6-r25a-5m-train450-colab",
            "phase6-r25b-10m-train450-colab",
            "phase6-r25d-hardening-v2-gcp",
            "phase6-r25e-5m-train450-gcp",
            "phase6-r26a-5m-train450-colab",
            "phase6-r26b-10m-train450-colab",
            "phase6-r26d-hardening-v2-gcp",
            "phase7-r27a-51m-32k-train800-gcp",
            "phase7-r27b-51m-32k-hardening-gcp",
            "phase7-r27c-51m-32k-train800-colab",
            "phase7-r28a-51m-v5-32k-train800-gcp",
            "phase7-r28b-51m-v5-32k-hardening-gcp",
            "phase7-r28c-51m-v5-32k-train800-colab",
            "phase7-r28d-51m-v5-32k-hardening-colab",
            "p8-r29d-t1200-51m-colab",
        ],
        help="Initial HF rounds to seed the local replay buffer",
    )
    ap.add_argument("--train-suite", default="constructed-train-1200")
    ap.add_argument("--hardening-suite", default="constructed-2", help="Focused meta-hardening suite mixed into self-play ('' disables)")
    ap.add_argument("--hardening-frac", type=float, default=0.40, help="Fraction of GPU self-play units played on --hardening-suite")
    ap.add_argument("--eval-suite", default="constructed-2")
    ap.add_argument("--ood-suite", default="constructed-ood-2", help="Out-of-distribution generalization suite directory under archbench/")
    ap.add_argument("--gpu-units", type=int, default=40, help="GPU selfplay-gpu units per round (40 x 20 = 800 games)")
    ap.add_argument("--cpu-units", type=int, default=0, help="CPU strict-1 companion units per round (0 = pure 32k GPU)")
    ap.add_argument("--unit-games", type=int, default=20)
    ap.add_argument("--day-unit-games", type=int, default=10)
    ap.add_argument("--ood-games", type=int, default=120, help="Held-out-deck OOD check games (pre-gate when screen is enabled)")
    ap.add_argument("--screen-games", type=int, default=0, help="Non-promoting constructed-2 screen games before SPRT gate (0 disables)")
    ap.add_argument("--screen-min-score", type=float, default=0.515, help="Minimum screen score to advance to OOD + SPRT gate")
    ap.add_argument("--screen-reset-score", type=float, default=0.475, help="Screen score at or below which latest resets to best")
    ap.add_argument("--ood-min-score", type=float, default=0.480, help="Minimum pre-gate OOD score to advance to SPRT gate")
    ap.add_argument("--gpu-iters", type=int, default=512)
    ap.add_argument("--cpu-iters", type=int, default=192)
    ap.add_argument("--fast-iters", type=int, default=24)
    ap.add_argument("--keep", type=int, default=400)
    ap.add_argument("--vloss", type=int, default=16)
    ap.add_argument("--act-q-fpu", type=int, default=1)
    ap.add_argument("--dyn-iters", type=int, default=1)
    ap.add_argument("--eval-every", type=int, default=2, help="Run GPU Archbench + SPRT gate every N generations")
    ap.add_argument("--eval-iters", type=int, default=256)
    ap.add_argument("--soup-k", type=int, default=3, help="Number of recent TxV3 checkpoints to soup before Bench/Gate (1 disables)")
    ap.add_argument("--bench-games", type=int, default=120)
    ap.add_argument("--gate-games", type=int, default=400)
    ap.add_argument("--gate-elo1", type=float, default=15.0)
    ap.add_argument("--gate-alpha", type=float, default=0.15)
    ap.add_argument("--gate-beta", type=float, default=0.15)
    ap.add_argument("--gate-cap-elo", type=float, default=10.0, help="Flag inconclusive games for review above this bound")
    ap.add_argument("--gate-cap-llr", type=float, default=0.12, help="Minimum LLR for finite-cap review")
    ap.add_argument("--gate-max-share", type=float, default=1.0)
    ap.add_argument("--max-unit-entropy", type=float, default=0.85, help="Quarantine pulled self-play units with policy_entropy >= threshold")
    ap.add_argument("--replay-window", type=int, default=12)
    ap.add_argument("--policy-recent", type=int, default=4)
    ap.add_argument("--pol-old-weight", type=float, default=0.15)
    ap.add_argument("--epochs", type=int, default=1)
    ap.add_argument("--bs", type=int, default=2048)
    ap.add_argument("--grad-accum", type=int, default=0)
    ap.add_argument("--grad-ckpt", type=int, default=2)
    ap.add_argument("--lr", type=float, default=4.0e-5)
    ap.add_argument("--muon-lr", type=float, default=0.0010)
    ap.add_argument("--ema", type=float, default=0.988, help="Per-step weight EMA decay inside train.py")
    ap.add_argument("--drop", type=float, default=0.08)
    ap.add_argument("--val-wd", type=float, default=0.05)
    ap.add_argument("--q-mix", type=float, default=0.15)
    ap.add_argument("--td-lambda", type=float, default=0.85)
    ap.add_argument("--pruned-q-weight", type=float, default=0.0)
    ap.add_argument("--val-drop", type=float, default=0.25)
    ap.add_argument("--val-trunk-scale", type=float, default=0.25)
    ap.add_argument("--ckpt-ema", type=float, default=0.05, help="Cross-generation weight EMA blend with parent checkpoint (0 disables)")
    ap.add_argument("--card-id-drop", type=float, default=0.35)
    ap.add_argument("--val-prob", type=float, default=0.50)
    ap.add_argument("--gpu-data-gb", type=float, default=2.0)
    ap.add_argument("--stage-chunk", type=int, default=180_000)
    ap.add_argument("--samples-per-epoch", type=int, default=200_000)
    ap.add_argument("--compile-train", action="store_true", help="Enable torch.compile during local training")
    ap.add_argument("--oracle-dir", default="", help="Frozen teacher/oracle checkpoint dir ('auto' uses --anc-ckpt; '' disables)")
    ap.add_argument("--oracle-cache-dir", default="", help="Optional local Oracle cache dir (defaults to <work_dir>/oracle_cache)")
    ap.add_argument("--oracle-mix", type=float, default=0.0)
    ap.add_argument("--teacher-no-hid", type=int, default=1, help="1: evaluate --oracle-dir as imperfect-info teacher without hidden hand")
    ap.add_argument("--priority", type=int, default=25, help="Round priority (> mana-zero's 15 so Phase 8 runs first)")
    ap.add_argument("--poll", type=int, default=20)
    ap.add_argument("--stall-cancel-secs", type=int, default=43200, help="Auto-cancel stranded queued units after N stalled seconds (0 disables)")
    ap.add_argument("--full-power-hours", default="", help="Local wall-clock window for full-power training (e.g. '1-9'; outside runs IDLE-priority gentle mode)")
    ap.add_argument("--no-purge-r2", action="store_true")
    ap.add_argument("--max-rounds", type=int, default=0)
    ap.set_defaults(replay_mode="balanced", low_power=False)
    ap.add_argument("--training-seed", type=int, default=0)
    args = ap.parse_args(argv)
    if (any(n <= 0 or n % 2 for n in (args.unit_games, args.day_unit_games, args.gate_games, args.bench_games))
            or args.ood_games < 0 or args.ood_games % 2
            or args.screen_games < 0 or args.screen_games % 2):
        ap.error("Unit and evaluation budgets must use whole seat-swapped pairs")
    return args


def main():
    args = parse_args()

    os.makedirs(args.work_dir, exist_ok=True)
    state_path = os.path.join(args.work_dir, "state.json")
    token = pathlib.Path(args.token_file).read_text(encoding="utf-8").strip()
    client = swarm.Client(args.coordinator, token)

    train_suite = os.path.join(args.repo, "archbench", args.train_suite)
    hardening_suite = os.path.join(args.repo, "archbench", args.hardening_suite) if args.hardening_suite else ""
    eval_suite = os.path.join(args.repo, "archbench", args.eval_suite)
    assert os.path.exists(os.path.join(train_suite, "suite.json")), f"Missing {train_suite}/suite.json"
    if hardening_suite:
        assert os.path.exists(os.path.join(hardening_suite, "suite.json")), f"Missing {hardening_suite}/suite.json"
    assert os.path.exists(os.path.join(eval_suite, "suite.json")), f"Missing {eval_suite}/suite.json"

    # Skip downloading old Phase 6/7 seed rounds once campaign has already upgraded to native TxV3
    existing_state = load_state(state_path)
    if existing_state is not None and existing_state.get("upgraded_to_txv3"):
        args.seed_rounds = []

    bundles, cpu_pmnet, ct_v3, seed_dirs = ensure_bootstrap_assets(args)
    if args.oracle_dir == "auto":
        args.oracle_dir = bundles[args.anc_ckpt][0] if args.anc_ckpt in bundles else ""
    if args.oracle_dir and not args.oracle_cache_dir:
        args.oracle_cache_dir = os.path.join(args.work_dir, "oracle_cache")

    state = existing_state
    if state is not None and not state.get("upgraded_to_txv3") and seed_dirs:
        existing_norm = {os.path.normcase(os.path.abspath(p)) for p in state.get("data_dirs", [])}
        missing_seeds = [p for p in seed_dirs if os.path.normcase(os.path.abspath(p)) not in existing_norm]
        if missing_seeds:
            merged_dirs = (missing_seeds + list(state.get("data_dirs", [])))[-args.replay_window :]
            state["data_dirs"] = merged_dirs
            save_state(state_path, state)
            log(f"Backfilled {len(missing_seeds)} historical HF seed rounds into replay buffer (total {len(merged_dirs)} dirs)")
    if state is None:
        g0_dir, g0_bundle = bundles[args.init_ckpt]
        g0_sha = swarm.sha256_file(g0_bundle)
        ancestors = [bundles[c][1] for c in (args.sib_ckpt, args.anc_ckpt) if c in bundles]
        bench0 = publish_gpu_bench(
            client,
            args.project,
            args.run,
            0,
            g0_bundle,
            f"{args.project}-{args.run}-g0 ({args.init_ckpt})",
            eval_suite,
            games=args.bench_games,
            unit_games=scheduled_unit_games(args),
            iters=args.eval_iters,
            vloss=args.vloss,
            act_q_fpu=args.act_q_fpu,
            seed_base=28_000_000,
        )
        log(f"Published Phase 8 Gen 0 GPU Archbench baseline (bench #{bench0['id']}, round #{bench0['round_id']})")
        state = {
            "project": args.project,
            "run": args.run,
            "arch": args.arch,
            "gen": 29,
            "best_gen": 0,
            "best_dir": g0_dir,
            "best_bundle": g0_bundle,
            "best_sha": g0_sha,
            "latest_dir": g0_dir,
            "upgraded_to_txv3": False,
            "promotions": 0,
            "ancestors": ancestors,
            "data_dirs": list(seed_dirs),
            "phase": "publish_selfplay",
            "active_round_id": None,
            "active_gate_id": None,
            "active_bench_round_id": bench0["round_id"],
            "cand_dir": None,
            "cand_bundle": None,
            "rounds_completed": 0,
        }
        save_state(state_path, state)

    while True:
        _set_self_priority(bool(args.full_power_hours) and not _in_full_power_window(args.full_power_hours))
        if args.max_rounds > 0 and state["rounds_completed"] >= args.max_rounds:
            log(f"Reached --max-rounds={args.max_rounds}; exiting cleanly.")
            return
        try:
            _step(args, client, state, state_path, train_suite, hardening_suite, eval_suite, cpu_pmnet, ct_v3)
        except (KeyboardInterrupt, SystemExit):
            raise
        except Exception as exc:
            log(f"Transient error in phase={state.get('phase')}: {exc}")
            traceback.print_exc()
            time.sleep(60)


def _step(args, client, state, state_path, train_suite, hardening_suite, eval_suite, cpu_pmnet, ct_v3):
    gen = state["gen"]
    phase = state["phase"]

    if phase == "publish_selfplay":
        if state["best_gen"] > 0:
            promoted = [n["sha256"] for n in client.call("GET", "/networks") if n["status"] == "promoted"]
            if promoted != [state["best_sha"]] or swarm.sha256_file(state["best_bundle"]) != state["best_sha"]:
                raise RuntimeError("Coordinator champion changed. Pausing self-play until reconciled.")
        seed_base = 29_000_000 + gen * 100_000
        hard_seed_base = 40_000_000 + gen * 100_000
        lat_dir = state.get("latest_dir") or ""
        lat_bundle = None
        if lat_dir and os.path.isdir(lat_dir) and os.path.abspath(lat_dir) != os.path.abspath(state["best_dir"]):
            cand_b = os.path.join(lat_dir, "bundle.pmnet")
            if not os.path.exists(cand_b) and (
                os.path.exists(os.path.join(lat_dir, "net.pt")) or os.path.exists(os.path.join(lat_dir, "model.pt"))
            ):
                net_tmp = model_mod.load_dir(lat_dir, "cpu", cardtext_path=ct_v3)
                model_mod.export_bundle(net_tmp, cand_b, meta={"arch": args.arch, "project": args.project, "run": args.run})
            if os.path.exists(cand_b):
                lat_bundle = cand_b
        weaknesses = {}
        if state.get("best_sha"):
            try:
                weaknesses = phase8_league.choose(args.work_dir, gen, state["best_bundle"], state["best_sha"])
            except (ValueError, OSError, KeyError, TypeError) as exc:
                log(f"Using default historical opponents after league read error ({type(exc).__name__})")
        units = make_phase8_selfplay_units(
            client,
            args.project,
            args.run,
            gen,
            state["best_bundle"],
            state["ancestors"],
            cpu_pmnet,
            train_suite,
            gpu_units=args.gpu_units,
            cpu_units=args.cpu_units,
            unit_games=args.unit_games,
            gpu_iters=args.gpu_iters,
            cpu_iters=args.cpu_iters,
            fast_iters=args.fast_iters,
            keep=args.keep,
            vloss=args.vloss,
            act_q_fpu=args.act_q_fpu,
            dyn_iters=args.dyn_iters,
            seed_base=seed_base,
            latest_bundle=lat_bundle,
            hardening_suite_dir=hardening_suite,
            hardening_frac=args.hardening_frac,
            hardening_seed_base=hard_seed_base,
            weaknesses=weaknesses,
        )
        units = list(split_units(units, scheduled_unit_games(args)))
        metadata = [{"seed": u["seed"], "games": u["games"], "suite": u["pins"]["suite"],
                     "learner": u["learner"].split("net=@", 1)[1].split("+", 1)[0]} for u in units]
        replay_dir = pathlib.Path(args.work_dir) / "data" / f"r{gen:03d}"
        replay_dir.mkdir(parents=True, exist_ok=True)
        save_state(replay_dir / "replay_units.json", metadata)
        st = swarm.publish(client, args.project, args.run, gen, units, priority=args.priority)
        state["active_round_id"] = st["id"]
        state["phase"] = "wait_selfplay"
        save_state(state_path, state)
        mix_tag = f"50/50 {os.path.basename(lat_dir)}+g{state['best_gen']}" if lat_bundle else f"100% g{state['best_gen']}"
        n_hard_u = sum(1 for u in units if u["pins"]["suite"] != args.train_suite)
        suite_tag = f"{len(units) - n_hard_u} {args.train_suite} + {n_hard_u} {args.hardening_suite}" if n_hard_u else args.train_suite
        log(
            f"Published Phase 8 R{gen} self-play round #{st['id']} "
            f"({sum(u['kind'] == 'selfplay-gpu' for u in units)} GPU @ {args.gpu_iters} iters [{mix_tag}; {suite_tag}] + {sum(u['kind'] == 'selfplay' for u in units)} CPU, prio={args.priority})"
        )

    elif phase == "wait_selfplay":
        rid = state["active_round_id"]
        wait_round_guarded(client, rid, poll=args.poll, wait_verify=True, stall_cancel_secs=args.stall_cancel_secs)
        out_dir = os.path.join(args.work_dir, "data", f"r{gen:03d}")
        records = client.call("GET", f"/rounds/{rid}/results?state=accepted")
        ms = swarm.pull_accepted(client, rid, out_dir, records=records)
        ms = filter_pulled_units_by_entropy(out_dir, ms, max_unit_entropy=args.max_unit_entropy)
        if not ms:
            log(f"Round #{rid} finished with 0 clean accepted units; advancing round counter")
            state["gen"] = gen + 1
            state["phase"] = "publish_selfplay"
            save_state(state_path, state)
            return
        try:
            summary = phase8_league_report.summarize(r for r in records if r["unit"] in ms)
            save_state(os.path.join(out_dir, "league.json"), summary)
        except (KeyError, ValueError, TypeError, OSError) as exc:
            log(f"League report skipped ({type(exc).__name__})")
        n_games = sum(len(m["games"]) for m in ms.values())
        log(f"Pulled {len(ms)} clean accepted units ({n_games} Obs-v6 games) into {out_dir}")
        state["data_dirs"] = [d for d in state["data_dirs"] if os.path.isdir(d)]
        if out_dir not in state["data_dirs"]:
            state["data_dirs"].append(out_dir)
        state["data_dirs"] = state["data_dirs"][-args.replay_window :]
        state["phase"] = "train"
        save_state(state_path, state)

    elif phase == "train":
        if state.get("last_ood"):
            check = state["last_ood"]
            rd = client.call("GET", f"/rounds/{check['id']}")
            if not any(rd["units"].get(k, 0) for k in ("queued", "leased", "complete")) and not rd["verify_pending"]:
                record = load_state(check["file"])
                try:
                    scores = phase8_eval.results(client, check["id"], check["games"])
                    record["ood"] = phase8_eval.interval(scores.values())
                    log(f"Out-of-distribution check: {record['ood']}")
                except ValueError as exc:
                    record["ood_error"] = str(exc)
                save_state(check["file"], record)
                state.pop("last_ood")
        cand_dir = os.path.join(args.work_dir, "checkpoints", f"r{gen}")
        init_dir = state.get("latest_dir") or state["best_dir"]
        if not (os.path.exists(os.path.join(init_dir, "net.pt")) or os.path.exists(os.path.join(init_dir, "model.pt"))):
            init_dir = state["best_dir"]
        first_up = needs_arch_upgrade(init_dir, args.arch)
        if first_up:
            log(f"Upgrading {init_dir} -> {args.arch} (Obs-v6, 32k buckets)")
        off_pol = int(state.get("best_gen", 0)) == 0
        cand_bundle = train_phase8_candidate(
            args, init_dir, state["data_dirs"], cand_dir, ct_v3, is_first_upgrade=first_up, off_policy=off_pol
        )
        rid = state["active_round_id"]
        client.call("POST", f"/admin/rounds/{rid}/trained", {})

        archive_ref = ""
        if args.hf_dataset:
            try:
                import hf_archive

                tok = resolve_hf_token()
                api = hf_archive.HfApi(token=tok)
                remote = f"{args.project}-{args.run}-r{gen:03d}"
                hf_archive.upload_data_dir(api, args.hf_dataset, state["data_dirs"][-1], remote_name=remote, compact=True)
                archive_ref = f"hf://datasets/{args.hf_dataset}/data/{remote}"
                log(f"Archived R{gen} -> {archive_ref}")
            except Exception as exc:
                log(f"HF archive skipped (non-fatal): {exc}")
        if not args.no_purge_r2:
            try:
                purged = client.call("POST", f"/admin/rounds/{rid}/purge-intake", {
                    "force": False,
                    "include_rejected": True,
                    "archive_ref": archive_ref or f"local:{state['data_dirs'][-1]}",
                })
                log(f"Purged R2 intake for round #{rid}: {purged}")
            except Exception as exc:
                log(f"Purge R2 intake skipped (non-fatal): {exc}")

        state["cand_dir"] = cand_dir
        state["cand_bundle"] = cand_bundle
        state["latest_dir"] = cand_dir
        state["upgraded_to_txv3"] = True
        last_ev_gen = int(state.get("last_eval_gen", 34 if gen >= 35 else 0))
        should_eval = (gen - last_ev_gen) >= max(1, args.eval_every)
        if should_eval:
            state["phase"] = "publish_eval"
        else:
            state["gen"] = gen + 1
            state["rounds_completed"] += 1
            state["active_round_id"] = None
            state["cand_dir"] = None
            state["cand_bundle"] = None
            state["phase"] = "publish_selfplay"
        save_state(state_path, state)

    elif phase == "publish_eval":
        already_prepared = (
            state.get("cand_dir")
            and state.get("cand_bundle")
            and os.path.exists(state["cand_bundle"])
            and (
                os.path.basename(state["cand_dir"]) == f"r{gen}_soup"
                or int(args.soup_k) <= 1
                or state.get("active_bench_round_id")
                or state.get("active_screen_round_id")
                or state.get("active_gate_id")
            )
        )
        if not already_prepared:
            eval_dir, eval_bundle = build_trajectory_soup(
                args.work_dir,
                gen,
                state["cand_dir"],
                ct_v3,
                args.arch,
                args.project,
                args.run,
                soup_k=args.soup_k,
            )
            state["cand_dir"] = eval_dir
            state["cand_bundle"] = eval_bundle
            save_state(state_path, state)
        is_soup = os.path.basename(state["cand_dir"]).endswith("_soup")
        cand_label = f"{args.project}-{args.run}-r{gen}-soup" if is_soup else f"{args.project}-{args.run}-r{gen}"
        base_label = f"{args.project}-{args.run}-g{state['best_gen']}"
        # Use fixed seed_base=28_000_000 on Archbench so every generation plays identical paired deals as g0
        if not state.get("active_bench_round_id"):
            bench = publish_gpu_bench(
                client,
                args.project,
                args.run,
                gen,
                state["cand_bundle"],
                cand_label,
                eval_suite,
                games=args.bench_games,
                unit_games=scheduled_unit_games(args),
                iters=args.eval_iters,
                vloss=args.vloss,
                act_q_fpu=args.act_q_fpu,
                seed_base=28_000_000,
            )
            state["active_bench_round_id"] = bench["round_id"]
            save_state(state_path, state)
            log(f"Published GPU Archbench for {cand_label}: bench #{bench['id']} (round #{bench['round_id']})")
        if args.screen_games > 0:
            if not state.get("active_screen_round_id"):
                s_units = phase8_eval.match_units(
                    client, f"{args.project}-screen", args.run, gen,
                    state["cand_bundle"], state["best_bundle"], eval_suite,
                    args.screen_games, 55_000_000 + gen * 10_000,
                    scheduled_unit_games(args), search_gpu_common(args.vloss, args.act_q_fpu), args.eval_iters,
                )
                s_rid = phase8_eval.publish_once(client, s_units, 42)
                state["active_screen_round_id"] = s_rid
                log(f"Published {args.screen_games}g non-promoting screen for {cand_label} vs {base_label} (round #{s_rid})")
            state["last_eval_gen"] = gen
            state["phase"] = "wait_screen"
            save_state(state_path, state)
        else:
            state["last_eval_gen"] = gen
            state["phase"] = "publish_gate"
            save_state(state_path, state)

    elif phase == "wait_screen":
        s_rid = state["active_screen_round_id"]
        wait_round_guarded(client, s_rid, poll=args.poll, wait_verify=True, stall_cancel_secs=args.stall_cancel_secs)
        if state.get("active_bench_round_id"):
            wait_round_guarded(
                client, state["active_bench_round_id"], poll=args.poll, wait_verify=True,
                stall_cancel_secs=args.stall_cancel_secs, min_done_frac=0.50,
            )
        eval_file = os.path.join(state["cand_dir"], "evaluation.json")
        audit = load_state(eval_file) or {}
        scores = phase8_eval.results(client, s_rid, args.screen_games)
        iv = phase8_eval.interval(scores.values())
        audit["screen"] = {"round": s_rid, "games": args.screen_games, **iv}
        save_state(eval_file, audit)
        log(f"Screen round #{s_rid} ({os.path.basename(state['cand_dir'])} vs g{state['best_gen']}): mean={iv['mean']:.4f} [{iv['lower']:.4f}, {iv['upper']:.4f}] ({iv['pairs']} pairs)")
        if iv["mean"] >= float(args.screen_min_score):
            if args.ood_games > 0:
                ood_suite = os.path.join(args.repo, "archbench", args.ood_suite)
                o_units = phase8_eval.match_units(
                    client, f"{args.project}-ood", args.run, gen,
                    state["cand_bundle"], state["best_bundle"], ood_suite,
                    args.ood_games, 72_000_000 + gen * 10_000,
                    scheduled_unit_games(args), search_gpu_common(args.vloss, args.act_q_fpu), args.eval_iters,
                )
                o_rid = phase8_eval.publish_once(client, o_units, 43)
                state["active_ood_round_id"] = o_rid
                state["phase"] = "wait_ood"
                save_state(state_path, state)
                log(f"Screen passed ({iv['mean']:.4f} >= {args.screen_min_score:.3f}); published {args.ood_games}g OOD check (round #{o_rid})")
            else:
                state["phase"] = "publish_gate"
                save_state(state_path, state)
        else:
            if iv["mean"] <= float(args.screen_reset_score):
                fb_dir = state["best_dir"]
                log(f"RESET latest_dir -> {os.path.basename(fb_dir)} after screen regression ({iv['mean']:.4f} <= {args.screen_reset_score:.3f})")
                state["latest_dir"] = fb_dir
            else:
                if iv["mean"] >= 0.50 and state.get("cand_dir"):
                    state["best_txv3_dir"] = state["cand_dir"]
                log(f"KEPT best=g{state['best_gen']}, skipping full gate after screen {iv['mean']:.4f} (< {args.screen_min_score:.3f}); continuing from r{gen}")
            state["gen"] = gen + 1
            state["rounds_completed"] += 1
            state["active_round_id"] = None
            state["active_gate_id"] = None
            state["active_bench_round_id"] = None
            state["active_screen_round_id"] = None
            state["active_ood_round_id"] = None
            state["cand_dir"] = None
            state["cand_bundle"] = None
            state["phase"] = "publish_selfplay"
            save_state(state_path, state)

    elif phase == "wait_ood":
        o_rid = state["active_ood_round_id"]
        wait_round_guarded(client, o_rid, poll=args.poll, wait_verify=True, stall_cancel_secs=args.stall_cancel_secs)
        eval_file = os.path.join(state["cand_dir"], "evaluation.json")
        audit = load_state(eval_file) or {}
        scores = phase8_eval.results(client, o_rid, args.ood_games)
        ood_iv = phase8_eval.interval(scores.values())
        audit["ood"] = {"round": o_rid, "games": args.ood_games, **ood_iv}
        save_state(eval_file, audit)
        log(f"OOD check round #{o_rid}: mean={ood_iv['mean']:.4f} [{ood_iv['lower']:.4f}, {ood_iv['upper']:.4f}] ({ood_iv['pairs']} pairs)")
        if ood_iv["mean"] >= float(args.ood_min_score):
            state["phase"] = "publish_gate"
            save_state(state_path, state)
            log(f"OOD check passed ({ood_iv['mean']:.4f} >= {args.ood_min_score:.3f}); advancing to {args.gate_games}g SPRT gate")
        else:
            log(f"KEPT best=g{state['best_gen']}, skipping SPRT gate after OOD {ood_iv['mean']:.4f} (< {args.ood_min_score:.3f}); continuing from r{gen}")
            state["gen"] = gen + 1
            state["rounds_completed"] += 1
            state["active_round_id"] = None
            state["active_gate_id"] = None
            state["active_bench_round_id"] = None
            state["active_screen_round_id"] = None
            state["active_ood_round_id"] = None
            state["cand_dir"] = None
            state["cand_bundle"] = None
            state["phase"] = "publish_selfplay"
            save_state(state_path, state)

    elif phase == "publish_gate":
        is_soup = os.path.basename(state["cand_dir"]).endswith("_soup")
        cand_label = f"{args.project}-{args.run}-r{gen}-soup" if is_soup else f"{args.project}-{args.run}-r{gen}"
        base_label = f"{args.project}-{args.run}-g{state['best_gen']}"
        if not state.get("active_gate_id"):
            gate = publish_gpu_sprt_gate(
                client,
                args.project,
                args.run,
                gen,
                state["cand_bundle"],
                cand_label,
                state["best_bundle"],
                base_label,
                eval_suite,
                games=args.gate_games,
                unit_games=scheduled_unit_games(args),
                iters=args.eval_iters,
                vloss=args.vloss,
                act_q_fpu=args.act_q_fpu,
                seed_base=28_500_000 + gen * 10_000,
                elo1=args.gate_elo1,
                alpha=args.gate_alpha,
                beta=args.gate_beta,
                max_share=args.gate_max_share,
            )
            state["active_gate_id"] = gate["id"]
            log(f"Published SPRT gate #{gate['id']} for {cand_label} vs {base_label} (max {args.gate_games}g, elo1={args.gate_elo1}, a={args.gate_alpha}, b={args.gate_beta})")
        state["phase"] = "wait_eval"
        save_state(state_path, state)

    elif phase == "wait_eval":
        gate_res = wait_gate(client, state["active_gate_id"], poll=args.poll, stall_cancel_secs=args.stall_cancel_secs)
        if state.get("active_bench_round_id"):
            wait_round_guarded(
                client,
                state["active_bench_round_id"],
                poll=args.poll,
                wait_verify=True,
                stall_cancel_secs=args.stall_cancel_secs,
                min_done_frac=0.50,
            )
        played_g = int(gate_res["wins"]) + int(gate_res["draws"]) + int(gate_res["losses"])
        cap_passed = (
            gate_res["status"] == "inconclusive"
            and played_g >= max(100, int(args.gate_games * 0.90))
            and float(gate_res["elo"]) >= float(args.gate_cap_elo)
            and float(gate_res["llr"]) >= float(args.gate_cap_llr)
        )
        sprt_passed = confirmed_promotion(client, gate_res, state)
        eval_file = os.path.join(state["cand_dir"], "evaluation.json")
        audit = load_state(eval_file) or {}
        audit.update({
            "gate": gate_res["id"], "decision": gate_res["status"], "finite_cap_review": cap_passed,
            "llr": gate_res["llr"], "sprt_boundary_crossed": gate_res["llr"] >= gate_res["upper_bound"],
            "candidate": gate_res["candidate_sha"], "baseline": gate_res["baseline_sha"],
        })
        if cap_passed:
            log(f"REVIEW gate {gate_res['id']} reached finite cap. Keeping coordinator champion.")
        try:
            scores = phase8_eval.results(client, gate_res["round_id"], played_g)
            audit["paired"] = phase8_eval.interval(scores.values())
        except (RuntimeError, ValueError) as exc:
            log(f"Pair report unavailable: {exc}")
        if sprt_passed and args.ood_games and not audit.get("ood"):
            # A separate non-promoting match when OOD was not already run pre-gate. Never replace the fixed host@s6 benchmark.
            units = phase8_eval.match_units(
                client, args.project+"-ood", args.run, gen, state["cand_bundle"], state["best_bundle"],
                os.path.join(args.repo, "archbench", args.ood_suite), args.ood_games, 72_000_000 + gen*10_000,
                scheduled_unit_games(args), search_gpu_common(args.vloss, args.act_q_fpu), args.eval_iters)
            audit["ood_round"] = phase8_eval.publish_once(client, units, args.priority + 1)
        save_state(eval_file, audit)
        diverged = (
            gate_res["status"] in ("failed", "rejected")
            or (gate_res["losses"] >= gate_res["wins"] + 8 and gate_res["elo"] <= -15.0)
        )
        if sprt_passed:
            log(
                f"PROMOTED {gate_res['candidate_label']} "
                f"({gate_res['wins']}W-{gate_res['draws']}D-{gate_res['losses']}L, elo {gate_res['elo']:+.1f}, llr {gate_res['llr']:.2f})"
            )
            if state["best_bundle"] not in state["ancestors"]:
                state["ancestors"].append(state["best_bundle"])
            state["ancestors"] = state["ancestors"][-6:]
            if "ood_round" in audit:
                state["last_ood"] = {"id": audit["ood_round"], "games": args.ood_games,
                                     "file": os.path.join(state["cand_dir"], "evaluation.json")}
            state["best_gen"] = gen
            state["best_dir"] = state["cand_dir"]
            state["best_bundle"] = state["cand_bundle"]
            state["best_sha"] = swarm.sha256_file(state["cand_bundle"])
            state["best_txv3_dir"] = state["cand_dir"]
            state["latest_dir"] = state["cand_dir"]
            state["promotions"] = int(state.get("promotions", 0)) + 1
            # Upload promoted checkpoint to HF model repo
            try:
                from huggingface_hub import HfApi

                tok = resolve_hf_token()
                if tok:
                    api = HfApi(token=tok)
                    api.upload_folder(
                        repo_id=args.models_repo,
                        repo_type="model",
                        folder_path=state["cand_dir"],
                        path_in_repo=f"checkpoints/{args.project}-{args.run}-r{gen}",
                        commit_message=f"Promote Mana@Home {args.project}-{args.run}-r{gen} (elo {gate_res['elo']:+.1f})",
                    )
                    log(f"Uploaded promoted checkpoint to hf://{args.models_repo}/checkpoints/{args.project}-{args.run}-r{gen}")
            except Exception as exc:
                log(f"HF checkpoint upload skipped (non-fatal): {exc}")
        elif diverged:
            fb_dir = state["best_dir"]
            if int(state.get("best_gen", 0)) == 0 and state.get("best_txv3_dir") and os.path.isdir(state["best_txv3_dir"]):
                fb_dir = state["best_txv3_dir"]
            log(f"RESET latest_dir -> {os.path.basename(fb_dir)} after regression ({gate_res['elo']:+.1f} Elo)")
            state["latest_dir"] = fb_dir
        else:
            played_g = int(gate_res["wins"]) + int(gate_res["draws"]) + int(gate_res["losses"])
            if played_g >= 100 and float(gate_res["elo"]) >= 0.0 and state.get("cand_dir"):
                state["best_txv3_dir"] = state["cand_dir"]
            log(f"KEPT best=g{state['best_gen']}, continuing from r{gen} ({gate_res['status']} {gate_res['elo']:+.1f} Elo)")

        state["gen"] = gen + 1
        state["rounds_completed"] += 1
        state["active_round_id"] = None
        state["active_gate_id"] = None
        state["active_bench_round_id"] = None
        state["active_screen_round_id"] = None
        state["active_ood_round_id"] = None
        state["cand_dir"] = None
        state["cand_bundle"] = None
        state["phase"] = "publish_selfplay"
        save_state(state_path, state)


if __name__ == "__main__":
    main()
