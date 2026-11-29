"""Phase 7 Model Soup Builder for TxV2 (Obs-v5 / 32k) Checkpoints.

Downloads N diverse basin checkpoints from Hugging Face, validates identical `arch.json`,
uniformly averages floating-point state_dict weights in fp32 (preserving integer/non-float buffers),
runs a synthetic Obs-v5 forward-pass sanity check, and uploads `checkpoints/<name>` back to HF.
"""

import argparse
import json
import os
import sys

import torch
from huggingface_hub import HfApi, snapshot_download


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--name", required=True, help="output soup checkpoint name on HF")
    ap.add_argument("--members", nargs="+", required=True, help="2+ member checkpoint names on HF")
    ap.add_argument("--models-repo", default="nerijs/playmat-ai-checkpoints")
    ap.add_argument("--work-dir", default="/tmp/playmat_p7soup")
    ap.add_argument("--no-upload", action="store_true")
    args = ap.parse_args()

    tok = os.environ.get("HF_TOKEN")
    if not tok and not args.no_upload:
        sys.exit("PHASE7_SOUP error: HF_TOKEN env var not set")

    work = os.path.abspath(args.work_dir)
    os.makedirs(work, exist_ok=True)
    pats = ["code/rl/model.py", "code/rl/cardtext.py", "cardtext/card_registry_32k.txt"]
    for c in args.members:
        pats += [f"checkpoints/{c}/net.pt", f"checkpoints/{c}/arch.json"]

    print(f"PHASE7_SOUP building {args.name} from {len(args.members)} members: {args.members}", flush=True)
    snapshot_download(
        repo_id=args.models_repo,
        repo_type="model",
        local_dir=work,
        allow_patterns=pats,
        token=tok,
    )

    sds = []
    arch0 = None
    for c in args.members:
        d = os.path.join(work, "checkpoints", c)
        arch = json.load(open(os.path.join(d, "arch.json")))
        if arch0 is None:
            arch0 = arch
        else:
            assert arch == arch0, f"arch mismatch for {c}: {arch} != {arch0}"
        sds.append(torch.load(os.path.join(d, "net.pt"), map_location="cpu", weights_only=True))

    avg = {}
    for k, v0 in sds[0].items():
        if v0.is_floating_point():
            acc = torch.zeros_like(v0, dtype=torch.float32)
            for sd in sds:
                acc.add_(sd[k].float())
            acc.div_(float(len(sds)))
            avg[k] = acc.to(v0.dtype)
        else:
            avg[k] = v0.clone()

    out_dir = os.path.join(work, "out", args.name)
    os.makedirs(out_dir, exist_ok=True)
    torch.save(avg, os.path.join(out_dir, "net.pt"))
    with open(os.path.join(out_dir, "arch.json"), "w") as f:
        json.dump(arch0, f, indent=2)
    with open(os.path.join(out_dir, "report.json"), "w") as f:
        json.dump({"soup_members": args.members, "arch": arch0}, f, indent=2)

    # Sanity-check loading & dummy forward pass
    rl_dir = os.path.join(work, "code", "rl")
    sys.path.insert(0, rl_dir)
    import model as rl_model

    net = rl_model.load_dir(out_dir, torch.device("cpu")).eval()
    B, E, A, P = 2, 8, 4, 6
    b = {
        "glob": torch.zeros(B, net.glob_f),
        "ents": torch.zeros(B, E, net.ent_f),
        "ent_ids": torch.ones(B, E, dtype=torch.long),
        "ent_mask": torch.ones(B, E, dtype=torch.bool),
        "ent_rel_idx": torch.full((B, E, net.rel_k), 255, dtype=torch.long),
        "ent_rel_type": torch.zeros((B, E, net.rel_k), dtype=torch.long),
        "acts": torch.zeros(B, A, net.act_f),
        "act_ids": torch.ones(B, A, dtype=torch.long),
        "act_mask": torch.ones(B, A, dtype=torch.bool),
        "act_ent_idx": torch.zeros((B, A), dtype=torch.long),
        "pool": torch.ones(B, P, dtype=torch.long),
    }
    with torch.no_grad():
        logits, v, h, aq = net.forward_with_act_q(b)
        assert torch.isfinite(logits).all() and torch.isfinite(v).all() and torch.isfinite(aq).all()
    print(f"PHASE7_SOUP verified {args.name}: {rl_model.params(net)} params, buckets={net.buckets}, obs=({net.ent_f}/{net.act_f}/{net.glob_f}, rel_k={net.rel_k})", flush=True)

    if not args.no_upload:
        api = HfApi(token=tok)
        api.upload_folder(
            folder_path=out_dir,
            path_in_repo=f"checkpoints/{args.name}",
            repo_id=args.models_repo,
            repo_type="model",
            commit_message=f"Phase 7 Model Soup: {args.name} ({len(args.members)} members)",
        )
        print(f"PHASE7_SOUP UPLOADED checkpoints/{args.name} OK", flush=True)


if __name__ == "__main__":
    main()
