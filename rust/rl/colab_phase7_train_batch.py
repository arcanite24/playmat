"""Shared-Data Multi-Checkpoint GPU Trainer (`32k` `Obs-v5/v6` `TxV2/TxV3` + Persistent Oracle Cache).

Loads the multi-million-decision harmonized `32k` dataset ONCE, loads or computes frozen Oracle
distillation targets ONCE (syncing per-round `.npz` sidecars with Hugging Face `oracle_cache/<tag>/`),
frees `hid`/`hid_ids` RAM when no `--oracle-mode` job needs it, and runs one or more
`train.train_main(..., shared_data=data)` jobs sequentially with 16-byte-aligned bucketed batching.
"""

import argparse
import gc
import json
import os
import sys
import time


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--jobs-json", required=True, help="JSON list (or path to .json file) of job specs")
    ap.add_argument("--rounds", nargs="+", required=True, help="data/<round> names in dataset repo (oldest -> newest)")
    ap.add_argument("--oracle-ckpt", default="oracle-txv2-58m")
    ap.add_argument("--oracle-cache-dir", default=None, help="local dir for persistent per-round oracle .npz sidecars")
    ap.add_argument("--no-oracle-cache-upload", action="store_true", help="do not upload new oracle .npz sidecars to dataset repo")
    ap.add_argument("--td-lambda", type=float, default=0.50)
    ap.add_argument("--target-buckets", type=int, default=32768)
    ap.add_argument("--models-repo", default="nerijs/playmat-ai-checkpoints")
    ap.add_argument("--dataset-repo", default="nerijs/playmat-ai-selfplay")
    ap.add_argument("--work-dir", default="/tmp/playmat_train")
    ap.add_argument("--no-upload", action="store_true")
    args = ap.parse_args()

    t0 = time.time()
    jobs = json.load(open(args.jobs_json)) if os.path.exists(args.jobs_json) else json.loads(args.jobs_json)
    assert isinstance(jobs, list) and len(jobs) > 0, "jobs-json must be a non-empty list"

    import numpy as np
    import torch
    from huggingface_hub import HfApi, snapshot_download

    tok = os.environ.get("HF_TOKEN")
    if not tok and not args.no_upload:
        sys.exit("BATCH_TRAIN error: HF_TOKEN env var not set")

    dev = torch.device("cuda" if torch.cuda.is_available() else "cpu")
    gb = torch.cuda.get_device_properties(0).total_memory / 2**30 if dev.type == "cuda" else 0.0
    eff_gpu_gb = max(0.0, round(gb - 14.0, 1)) if dev.type == "cuda" else 0.0
    print(
        f"BATCH_TRAIN jobs={[j['name'] for j in jobs]} rounds={len(args.rounds)} "
        f"device={torch.cuda.get_device_name(0) if dev.type == 'cuda' else 'CPU'} ({gb:.1f} GB, gpu_data_gb={eff_gpu_gb})",
        flush=True,
    )

    work = os.path.abspath(args.work_dir)
    os.makedirs(work, exist_ok=True)

    # 1. Pull RL code, cardtext tables, init checkpoints, and oracle checkpoint
    init_ckpts = list(dict.fromkeys(j["init_ckpt"] for j in jobs if j.get("init_ckpt")))
    code_pats = [
        "code/rl/train.py", "code/rl/model.py", "code/rl/data.py", "code/rl/cardtext.py", "code/rl/hf_archive.py",
        "cardtext/*",
    ]
    for c in init_ckpts:
        code_pats.append(f"checkpoints/{c}/*")
    if args.oracle_ckpt:
        code_pats.append(f"checkpoints/{args.oracle_ckpt}/*")

    print(f"BATCH_TRAIN downloading code, cardtext, oracle={args.oracle_ckpt}, inits={init_ckpts}...", flush=True)
    snapshot_download(
        repo_id=args.models_repo,
        repo_type="model",
        local_dir=work,
        allow_patterns=code_pats,
        token=tok,
    )
    rl_dir = os.path.join(work, "code", "rl")
    os.makedirs(os.path.join(rl_dir, "data"), exist_ok=True)
    for fn in (
        "cardtext.npy",
        "cardtext_sem.npy",
        "cardtext_v2_4k.npy",
        "cardtext_v2_32k.npy",
        "cardtext_v3_4k.npy",
        "cardtext_v3_32k.npy",
        "card_registry_32k.txt",
    ):
        src = os.path.join(work, "cardtext", fn)
        dst = os.path.join(rl_dir, "data", fn)
        if os.path.exists(src) and not os.path.exists(dst):
            os.symlink(src, dst)

    sys.path.insert(0, rl_dir)
    os.chdir(rl_dir)
    from data import Data, N_ENT, N_ACT, N_POOL, TRAIN_BUCKETS
    from model import build, load_dir, params, REL_K, TXV2_PRESETS, TXV3_PRESETS
    import train as rl_train

    # 1b. 15-second upfront VRAM smoke test for the first job BEFORE downloading self-play rounds!
    if dev.type == "cuda":
        j0 = jobs[0]
        bs0 = int(j0.get("bs", 2048))
        b_batch0 = bool(j0.get("bucket_batch", 1))
        g_accum0 = int(j0.get("grad_accum", 0))
        g_ckpt0 = int(j0.get("grad_ckpt", 0))
        print(
            f"BATCH_TRAIN running upfront VRAM smoke test for {j0['name']} "
            f"(bs={bs0}, bucket_batch={b_batch0}, grad_accum={g_accum0}, grad_ckpt={g_ckpt0})...",
            flush=True,
        )
        if j0.get("init_ckpt"):
            sm_net = load_dir(
                os.path.join(work, "checkpoints", j0["init_ckpt"]),
                dev,
                drop=float(j0.get("drop", 0.10)),
                upgrade_buckets=int(j0.get("upgrade_buckets", 0)),
                upgrade_obsv5=bool(j0.get("upgrade_obsv5", False)),
                upgrade_obsv6=bool(j0.get("upgrade_obsv6", False)),
                upgrade_arch=j0.get("upgrade_arch"),
                grad_ckpt=g_ckpt0,
                cardtext_path=j0.get("cardtext"),
            ).train()
        else:
            arch0 = str(j0.get("arch", "txv3-85m"))
            kw0 = rl_train.tx_sizes(str(j0.get("tx", "{}")))
            kw0["drop"] = float(j0.get("drop", 0.10))
            if j0.get("buckets", 0) > 0:
                kw0["buckets"] = int(j0["buckets"])
            if j0.get("cardtext"):
                kw0["cardtext_path"] = str(j0["cardtext"])
            if float(j0.get("card_id_drop", 0.50)) > 0:
                kw0["id_drop"] = float(j0.get("card_id_drop", 0.50))
            if g_ckpt0 > 0 and (arch0 in ("txv2", "txv3") or arch0 in TXV2_PRESETS or arch0 in TXV3_PRESETS):
                kw0["grad_ckpt"] = g_ckpt0
            sm_net = build({"arch": arch0, **kw0}).to(dev).train()

        if j0.get("compile", True):
            os.environ.setdefault("TORCHINDUCTOR_FX_GRAPH_CACHE", "1")
            if hasattr(torch, "_dynamo") and hasattr(torch._dynamo, "config"):
                torch._dynamo.config.cache_size_limit = max(128, int(getattr(torch._dynamo.config, "cache_size_limit", 8)))
                torch._dynamo.config.recompile_limit = max(128, int(getattr(torch._dynamo.config, "recompile_limit", 8)))
                if hasattr(torch._dynamo.config, "accumulated_cache_size_limit"):
                    torch._dynamo.config.accumulated_cache_size_limit = max(
                        1024, int(getattr(torch._dynamo.config, "accumulated_cache_size_limit", 64))
                    )
            sm_fn = torch.compile(sm_net, dynamic=False, mode="default")
        else:
            sm_fn = sm_net
        sm_glob_f = int(getattr(sm_net, "glob_f", 129))
        sm_ent_f = int(getattr(sm_net, "ent_f", 81))
        sm_act_f = int(getattr(sm_net, "act_f", 93))
        sm_rk = int(getattr(sm_net, "rel_k", REL_K))
        sm_bk = min(16000, int(getattr(sm_net, "buckets", 32768)))
        sm_or = bool(j0.get("oracle_mode", False))
        sm_heavy = bool(getattr(sm_net, "d", 0) >= 640 or getattr(sm_net, "layers", 0) >= 18)
        sched0 = rl_train._bucket_step_schedule(bs0, g_accum0, dev, oracle_mode=sm_or, heavy_arch=sm_heavy) if b_batch0 else None
        smoke_shapes = (
            [(m_bs, max_e + (16 if sm_or else 0), max_a) for (max_e, max_a, m_bs, _acc) in sched0]
            if sched0 is not None
            else [(bs0, N_ENT + (15 if sm_or else 0), N_ACT)]
        )
        torch.cuda.reset_peak_memory_stats(dev)
        has_tr_heads = hasattr(sm_net, "act_q_head") and getattr(sm_net, "act_q_head", None) is not None and getattr(sm_net, "threat", None) is not None
        for mbs, s_e, s_a in smoke_shapes:
            dummy_b = {
                "glob": torch.randn(mbs, sm_glob_f, device=dev, dtype=torch.bfloat16),
                "ents": torch.randn(mbs, s_e, sm_ent_f, device=dev, dtype=torch.bfloat16),
                "ent_ids": torch.randint(1, sm_bk, (mbs, s_e), device=dev),
                "ent_mask": torch.ones(mbs, s_e, dtype=torch.bool, device=dev),
                "ent_rel_idx": torch.full((mbs, s_e, sm_rk), 255, dtype=torch.long, device=dev) if sm_rk > 1 else torch.full((mbs, s_e), 255, dtype=torch.long, device=dev),
                "ent_rel_type": torch.zeros((mbs, s_e, sm_rk), dtype=torch.long, device=dev) if sm_rk > 1 else torch.zeros((mbs, s_e), dtype=torch.long, device=dev),
                "acts": torch.randn(mbs, s_a, sm_act_f, device=dev, dtype=torch.bfloat16),
                "act_ids": torch.randint(1, sm_bk, (mbs, s_a), device=dev),
                "act_mask": torch.ones(mbs, s_a, dtype=torch.bool, device=dev),
                "act_ent_idx": torch.zeros((mbs, s_a), dtype=torch.long, device=dev),
                "pool": torch.randint(1, sm_bk, (mbs, N_POOL), device=dev),
            }
            with torch.autocast("cuda", dtype=torch.bfloat16):
                if has_tr_heads:
                    pt_sm = sm_net.emb.projected_text().detach().requires_grad_(True) if hasattr(sm_net, "emb") and hasattr(sm_net.emb, "projected_text") else None
                    logits, v, h, vfeat, act_emb, aq, bl, th = sm_fn(dummy_b, proj_text=pt_sm, return_train_heads=True)
                else:
                    pt_sm = None
                    logits, v, h, vfeat, act_emb, aq = sm_fn(dummy_b, return_act_q_logits=True)
                    bl = sm_net.belief_logits(h, dummy_b["pool"])
                    th = sm_net.threat_logits(h) if getattr(sm_net, "threat", None) is not None else logits[:, :1]
                loss = logits.float().mean() + v.float().mean() + aq.float().mean() + bl.float().mean() + th.float().mean()
            loss.backward()
            if pt_sm is not None and pt_sm.grad is not None:
                with torch.autocast("cuda", dtype=torch.bfloat16):
                    pt_live = sm_net.emb.projected_text()
                pt_live.backward(pt_sm.grad.to(pt_live.dtype))
            sm_net.zero_grad(set_to_none=True)
        peak_gb = torch.cuda.max_memory_allocated(dev) / 2**30
        print(f"BATCH_TRAIN VRAM smoke test PASSED: peak={peak_gb:.2f} GB / {gb:.1f} GB (bs={bs0}, shapes={smoke_shapes})", flush=True)
        del sm_fn, sm_net, dummy_b, logits, v, h, vfeat, act_emb, aq, bl, th, loss
        gc.collect()
        torch.cuda.empty_cache()

    # 2. Pull compacted self-play rounds from dataset repo
    allow_data = [f"data/{r}/merged.*" for r in args.rounds]
    print(f"BATCH_TRAIN downloading {len(args.rounds)} rounds from {args.dataset_repo}...", flush=True)
    t_dl = time.time()
    snapshot_download(
        repo_id=args.dataset_repo,
        repo_type="dataset",
        local_dir=work,
        allow_patterns=allow_data,
        token=tok,
    )
    print(f"BATCH_TRAIN downloaded {len(args.rounds)} rounds in {time.time() - t_dl:.1f} s", flush=True)

    round_dirs = [os.path.join(work, "data", r) for r in args.rounds]
    need_oracle_distill = bool(args.oracle_ckpt and any(float(j.get("oracle_mix", 0.0)) > 0.0 and not bool(j.get("oracle_mode", False)) for j in jobs))
    need_oracle_train = any(bool(j.get("oracle_mode", False)) for j in jobs)
    need_hid = need_oracle_distill or need_oracle_train
    t_rd = time.time()
    data = Data(
        round_dirs,
        load_critic=need_hid,
        td_lambda=args.td_lambda,
        target_buckets=args.target_buckets,
    )
    print(
        f"BATCH_TRAIN loaded {len(data)} decisions from {len(data.infos)} games in {time.time() - t_rd:.1f} s "
        f"(target_buckets={args.target_buckets}, load_hid={need_hid})",
        flush=True,
    )

    # 3. Load or compute frozen Oracle distillation targets ONCE across all student jobs!
    oracle_dir = os.path.join(work, "checkpoints", args.oracle_ckpt) if args.oracle_ckpt else None
    oracle_cache_dir = os.path.abspath(args.oracle_cache_dir or os.path.join(work, "oracle_cache"))
    if need_oracle_distill and oracle_dir:
        o_af = os.path.join(oracle_dir, "arch.json")
        o_bk = int(json.load(open(o_af)).get("buckets", 4096)) if os.path.exists(o_af) else 4096
        up_bk = args.target_buckets if (args.target_buckets == 32768 and o_bk == 4096) else 0
        oracle_net = load_dir(oracle_dir, dev, upgrade_buckets=up_bk).eval()
        for p in oracle_net.parameters():
            p.requires_grad_(False)
        print(
            f"BATCH_TRAIN loading/computing oracle targets once using {args.oracle_ckpt} "
            f"({params(oracle_net)} params, buckets={getattr(oracle_net, 'buckets', 4096)})...",
            flush=True,
        )
        can_upload_cache = (not args.no_upload) and (not args.no_oracle_cache_upload)
        data.oracle_v, data.oracle_probs, data.oracle_act_q = rl_train.load_or_compute_oracle_targets(
            oracle_net,
            oracle_dir,
            data,
            round_dirs,
            dev,
            bs=2048,
            cache_dir=oracle_cache_dir,
            hf_cache_repo=args.dataset_repo,
            hf_token=tok,
            upload_cache=can_upload_cache,
        )
        del oracle_net
        if not need_oracle_train:
            data.load_critic = False
            data.hid = np.zeros((0, data.ents.shape[1]), dtype=np.float16)
            data.hid_ids = np.zeros(0, dtype=np.uint16)
            data.n_hid = np.zeros_like(data.n_hid)
            data.hid_off = np.zeros(len(data) + 1, dtype=np.int64)
        gc.collect()
        if dev.type == "cuda":
            torch.cuda.empty_cache()

    api = HfApi(token=tok) if not args.no_upload else None

    # 4. Run each training job reusing `shared_data` + cached oracle targets
    for idx, j in enumerate(jobs):
        name = j["name"]
        out_dir = os.path.join(work, "out", name)
        is_oracle_job = bool(j.get("oracle_mode", False))
        print(f"\n================ [{idx + 1}/{len(jobs)}] TRAINING {name} ================", flush=True)
        argv = [
            "--out", out_dir,
            "--no-critic",
            "--amp", str(j.get("amp", 1)),
            "--bs", str(j.get("bs", 2048)),
            "--bucket-batch", str(int(j.get("bucket_batch", 1))),
            "--grad-accum", str(int(j.get("grad_accum", 0))),
            "--grad-ckpt", str(int(j.get("grad_ckpt", 0))),
            "--epochs", str(j.get("epochs", 4)),
            "--lr", str(j.get("lr", 3e-4)),
            "--opt", str(j.get("opt", "muon")),
            "--muon-lr", str(j.get("muon_lr", 0.004)),
            "--drop", str(j.get("drop", 0.10)),
            "--card-id-drop", str(j.get("card_id_drop", 0.50)),
            "--val-prob", str(j.get("val_prob", 0.50)),
            "--val-wd", str(j.get("val_wd", 0.05)),
            "--value-weight", str(j.get("value_weight", 1.0)),
            "--belief-weight", str(j.get("belief_weight", 0.35)),
            "--belief-count-weight", str(j.get("belief_count_weight", 0.05)),
            "--aux-weight", str(j.get("aux_weight", 0.15)),
            "--act-q-weight", str(j.get("act_q_weight", 0.20)),
            "--pruned-q-margin", str(j.get("pruned_q_margin", 0.03)),
            "--pruned-q-weight", str(j.get("pruned_q_weight", 0.10)),
            "--threat-weight", str(j.get("threat_weight", 0.15)),
            "--opt-pol-weight", str(j.get("opt_pol_weight", 0.10)),
            "--q-mix", str(j.get("q_mix", 0.40)),
            "--td-lambda", str(args.td_lambda),
            "--ema", str(j.get("ema", 0.995)),
            "--policy-recent", str(j.get("policy_recent", 3)),
            "--recent-repeat", str(j.get("recent_repeat", 10)),
            "--pol-old-weight", str(j.get("pol_old_weight", 0.50)),
            "--recency-decay", str(j.get("recency_decay", 0.95)),
            "--samples-per-epoch", str(j.get("samples_per_epoch", 2500000)),
            "--stage-chunk", str(j.get("stage_chunk", 512000)),
            "--gpu-data-gb", str(eff_gpu_gb),
            "--cache-oracle", "1",
            "--oracle-cache-dir", oracle_cache_dir,
            "--seed", str(j.get("seed", 701 + idx)),
        ]
        if not args.no_upload and not args.no_oracle_cache_upload:
            argv += ["--oracle-cache-repo", args.dataset_repo]
        if j.get("recency_half_life", 0) > 0:
            argv += ["--recency-half-life", str(j["recency_half_life"])]
        if j.get("compile", True):
            argv += ["--compile"]
        if j.get("no_refit_value", True):
            argv += ["--no-refit-value"]
        if is_oracle_job:
            argv += ["--oracle-mode", "--oracle-hid-drop", str(j.get("oracle_hid_drop", 0.20))]
        elif oracle_dir and float(j.get("oracle_mix", 0.35)) > 0.0:
            argv += ["--oracle-dir", oracle_dir, "--oracle-mix", str(j.get("oracle_mix", 0.35))]
        if j.get("cardtext"):
            argv += ["--cardtext", str(j["cardtext"])]
        if j.get("tx"):
            argv += ["--tx", json.dumps(j["tx"]) if isinstance(j["tx"], dict) else str(j["tx"])]
        if j.get("val_bins", 0) > 0:
            argv += ["--val-bins", str(j["val_bins"])]
        if j.get("init_ckpt"):
            argv += ["--init", os.path.join(work, "checkpoints", j["init_ckpt"])]
            if j.get("upgrade_buckets", 0) > 0:
                argv += ["--upgrade-buckets", str(j["upgrade_buckets"])]
            if j.get("upgrade_val_bins", 0) > 0:
                argv += ["--upgrade-val-bins", str(j["upgrade_val_bins"])]
            if j.get("upgrade_obsv5", False):
                argv += ["--upgrade-obsv5"]
            if j.get("upgrade_obsv6", False):
                argv += ["--upgrade-obsv6"]
            if j.get("upgrade_arch"):
                argv += ["--upgrade-arch", str(j["upgrade_arch"])]
        else:
            argv += ["--arch", str(j.get("arch", "txv3-85m"))]
            if j.get("buckets", 0) > 0:
                argv += ["--buckets", str(j["buckets"])]
        for rd in round_dirs:
            argv += ["--data", rd]

        rl_train.train_main(argv, shared_data=data)
        gc.collect()
        if dev.type == "cuda":
            torch.cuda.empty_cache()

        if api is not None:
            print(f"BATCH_TRAIN uploading {out_dir} -> {args.models_repo}/checkpoints/{name}", flush=True)
            api.upload_folder(
                folder_path=out_dir,
                path_in_repo=f"checkpoints/{name}",
                repo_id=args.models_repo,
                repo_type="model",
                allow_patterns=["*.pt", "*.json", "*.jsonl"],
                commit_message=str(j.get("commit_message", f"Trained checkpoint: {name}")),
            )
            print(f"BATCH_TRAIN uploaded {name} OK", flush=True)

    print(f"BATCH_TRAIN ALL DONE ({len(jobs)} jobs) in {time.time() - t0:.1f} s", flush=True)


if __name__ == "__main__":
    main()
