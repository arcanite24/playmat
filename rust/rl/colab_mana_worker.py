#!/usr/bin/env python3
"""Zero-GCP Google Colab GPU Worker for Mana@Home (`https://mana.deimos.studio`).

Usage:
  colab run --gpu L4 --timeout 0 \
    --env "MANA_TOKEN=..." --env "HF_TOKEN=..." \
    rust/rl/colab_mana_worker.py --name colab-l4 --jobs 16 --units 20

Pulls the prebuilt Linux `playmat-worker` binary, `code/rl/*` (`infer_server.py`, `model.py`,
`cardtext.py`, `train.py`, `data.py`), `archbench/*`, and `Mage.Server/career-src/*` from
`nerijs/playmat-ai-checkpoints` and attaches directly to Mana@Home as a CUDA GPU worker (`--gpu auto`,
`--when always`), processing `selfplay-gpu`, GPU `bench`, and GPU `match` SPRT units.
"""

import argparse
import os
import resource
import subprocess
import sys
import tarfile
import time


def raise_nofile(target=8192):
    try:
        soft, hard = resource.getrlimit(resource.RLIMIT_NOFILE)
        if soft < target:
            nh = hard if (hard == resource.RLIM_INFINITY or hard >= target) else target
            resource.setrlimit(resource.RLIMIT_NOFILE, (min(target, nh) if nh != resource.RLIM_INFINITY else target, nh))
    except Exception:
        pass


def main():
    ap = argparse.ArgumentParser(description="Colab GPU Worker for Mana@Home")
    ap.add_argument("--coordinator", default=os.environ.get("MANA_COORDINATOR", "https://mana.deimos.studio"))
    ap.add_argument("--name", default=os.environ.get("MANA_NAME", "colab-gpu"))
    ap.add_argument("--jobs", type=int, default=0, help="Concurrent game workers (0 = auto from CPU/GPU)")
    ap.add_argument("--units", type=int, default=0, help="Stop after N units (0 = run until session/idle limit ends)")
    ap.add_argument("--max-empty-secs", type=int, default=240, help="Auto-exit after N seconds of empty queue (0 disables)")
    ap.add_argument("--max-runtime-secs", type=int, default=32400, help="Cleanly recycle between units after N seconds (default 9h)")
    ap.add_argument("--compile-server", type=int, default=0, help="1: enable torch.compile in infer_server.py; 0: fast aligned BF16 eager")
    ap.add_argument("--models-repo", default="nerijs/playmat-ai-checkpoints")
    ap.add_argument("--work-dir", default="/content/mana_worker")
    args = ap.parse_args()

    raise_nofile(8192)
    os.environ["MANA_INFER_COMPILE"] = "1" if args.compile_server else "0"
    mana_tok = os.environ.get("MANA_TOKEN", "").strip()
    if not mana_tok:
        sys.exit("ERROR: MANA_TOKEN env var is required")
    hf_tok = os.environ.get("HF_TOKEN", "").strip() or None

    subprocess.run([sys.executable, "-m", "pip", "install", "-q", "huggingface_hub", "hf_xet"], check=True)
    import torch
    from huggingface_hub import snapshot_download

    dev_name = torch.cuda.get_device_name(0) if torch.cuda.is_available() else "CPU"
    ncpu = os.cpu_count() or 4
    jobs = args.jobs if args.jobs > 0 else max(8, min(16, int(ncpu * 1.5)))
    print(
        f"COLAB_MANA_WORKER name={args.name} device={dev_name} cpus={ncpu} jobs={jobs} "
        f"units={args.units} max_empty_s={args.max_empty_secs} max_runtime_s={args.max_runtime_secs} "
        f"compile={bool(args.compile_server)}",
        flush=True,
    )

    work = os.path.abspath(args.work_dir)
    repo = os.path.join(work, "repo")
    os.makedirs(repo, exist_ok=True)
    os.makedirs(os.path.join(work, "state"), exist_ok=True)

    snapshot_download(
        repo_id=args.models_repo,
        repo_type="model",
        local_dir=repo,
        allow_patterns=[
            "bin/linux-x86_64/playmat-worker",
            "bin/colab_worker_assets.tar.gz",
        ],
        token=hf_tok,
    )

    assets_tar = os.path.join(repo, "bin", "colab_worker_assets.tar.gz")
    if not os.path.exists(assets_tar):
        sys.exit(f"ERROR: {assets_tar} not found in {args.models_repo}")
    with tarfile.open(assets_tar, "r:gz") as tf:
        try:
            tf.extractall(repo, filter="data")
        except TypeError:
            tf.extractall(repo)

    # playmat-worker expects <repo>/rust/rl/infer_server.py
    rl_dst = os.path.join(repo, "rust", "rl")
    os.makedirs(os.path.dirname(rl_dst), exist_ok=True)
    if not os.path.exists(rl_dst):
        os.symlink(os.path.join(repo, "code", "rl"), rl_dst)

    worker_bin = os.path.join(repo, "bin", "linux-x86_64", "playmat-worker")
    if not os.path.exists(worker_bin):
        sys.exit(f"ERROR: {worker_bin} not found in {args.models_repo}; upload bin/linux-x86_64/playmat-worker first")
    os.chmod(worker_bin, 0o755)

    tok_file = os.path.join(work, "worker.token")
    with open(tok_file, "w", encoding="utf-8") as f:
        f.write(mana_tok + "\n")
    os.chmod(tok_file, 0o600)

    cmd = [
        worker_bin,
        "run",
        "--coordinator", args.coordinator,
        "--name", args.name,
        "--token-file", tok_file,
        "--work", os.path.join(work, "state"),
        "--repo", repo,
        "--jobs", str(jobs),
        "--when", "always",
        "--gpu", "auto",
        "--infer-py", sys.executable,
    ]
    if args.units > 0:
        cmd += ["--units", str(args.units)]
    if args.max_empty_secs > 0:
        cmd += ["--max-empty-secs", str(args.max_empty_secs)]
    if args.max_runtime_secs > 0:
        cmd += ["--max-runtime-secs", str(args.max_runtime_secs)]

    t0 = time.time()
    print(f"STARTING playmat-worker -> {args.coordinator}", flush=True)
    rc = subprocess.call(cmd)
    print(f"COLAB_MANA_WORKER exited rc={rc} in {time.time() - t0:.1f}s", flush=True)
    sys.exit(rc)


if __name__ == "__main__":
    main()
