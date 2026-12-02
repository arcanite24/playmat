#!/usr/bin/env python3
"""Export Playmat Mana@Home models (`Tx`, `TxV2`, `TxV3`) to single-file quantized `.pmweb`
(`pmweb-v1`) bundles for the browser WebGPU + WASM SIMD128 inference runtime, and generate/publish
`browser/manifest.json` on Hugging Face (`nerijs/playmat-ai-checkpoints`).

Binary format (`pmweb-v1`):
  [0..4]    Magic: b"PMWB"
  [4..8]    u32 LE format version (1)
  [8..12]   u32 LE UTF-8 JSON header byte length
  [12..16]  u32 LE flags (0)
  [16..]    UTF-8 JSON header (padded with 0x00 to 16-byte boundary)
  [arena..] 16-byte aligned tensor payloads referenced by header["tensors"][i]["offset"]

Split-plane block quantization (block size = 32 along the last dimension):
  - "f32":  raw little-endian float32 (norms, biases, small heads, 1D params, dims not divisible by 32)
  - "q8_0": [quants: rows * blocks * 32 bytes (int8, 16-byte aligned)]
            + [pad to 16 bytes]
            + [scales: rows * blocks * 2 bytes (float16 LE)]
  - "q4_0": [quants: rows * blocks * 16 bytes (packed nibbles: lo=even, hi=odd, value = nibble - 8)]
            + [pad to 16 bytes]
            + [scales: rows * blocks * 2 bytes (float16 LE)]

Split-plane keeps every 32-weight block 16-byte aligned for WGSL `vec4<u32>` and WASM `v128` loads.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import struct
import sys
import time
from pathlib import Path
from typing import Any

import numpy as np
import torch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import model as model_mod  # noqa: E402

MAGIC = b"PMWB"
FORMAT_VERSION = 1
BLOCK_SIZE = 32
ALIGN = 16

HF_REPO = "nerijs/playmat-ai-checkpoints"
HF_RESOLVE_BASE = f"https://huggingface.co/{HF_REPO}/resolve/main/browser"

# Canonical 5-tier non-WotC MTG-inspired browser model roster (aligned with Mage.Web.Client/src/core/ai/catalog.ts)
BROWSER_ROSTER: list[dict[str, Any]] = [
    {
        "id": "sparkthopter-v1",
        "version": 1,
        "tier": "Tiny",
        "name": "Sparkthopter",
        "tagline": "Instant, lightweight neural opponent for phones and older laptops.",
        "recommendedFor": "Phones, tablets, low-power CPUs",
        "checkpoint": "phase5-final-1.3m-v4-soup",
        "paramsM": 2.06,
        "buckets": 4096,
        "defaultQuant": "q8_0",
        "defaultIters": 64,
        "quants": ["q8_0"],
    },
    {
        "id": "spellweaver-v1",
        "version": 1,
        "tier": "Small",
        "name": "Spellweaver",
        "tagline": "Balanced tempo and threat awareness with snappy CPU turns.",
        "recommendedFor": "All laptops and mobile devices",
        "checkpoint": "p6pre-5m-carddrop",
        "paramsM": 5.08,
        "buckets": 4096,
        "defaultQuant": "q8_0",
        "defaultIters": 96,
        "quants": ["q8_0"],
    },
    {
        "id": "riftmage-v1",
        "version": 1,
        "tier": "Medium",
        "name": "Riftmage",
        "tagline": "Sharp tactical combat and stack sequencing at desktop speed.",
        "recommendedFor": "Modern laptops and desktops",
        "checkpoint": "phase6-final-10m-v4-soup",
        "paramsM": 10.1,
        "buckets": 4096,
        "defaultQuant": "q8_0",
        "defaultIters": 128,
        "quants": ["q8_0", "q4_0"],
    },
    {
        "id": "grand-artificer-v1",
        "version": 1,
        "tier": "Large",
        "name": "Grand Artificer",
        "tagline": "32k-card TxV2 model with the strongest generalization across decks.",
        "recommendedFor": "Desktops and WebGPU-capable laptops",
        "checkpoint": "phase7-final-28m-v5-soup",
        "paramsM": 33.81,
        "buckets": 32768,
        "defaultQuant": "q8_0",
        "defaultIters": 128,
        "quants": ["q8_0", "q4_0"],
    },
    {
        "id": "astral-wyrm-v1",
        "version": 1,
        "tier": "Flagship",
        "name": "Astral Wyrm",
        "tagline": "Flagship 10-layer TxV2 powerhouse built for WebGPU GPUs.",
        "recommendedFor": "Desktop GPUs and Apple Silicon (WebGPU)",
        "checkpoint": "phase7-final-51m-v5-soup",
        "paramsM": 55.55,
        "buckets": 32768,
        "defaultQuant": "q8_0",
        "defaultIters": 192,
        "quants": ["q8_0", "q4_0"],
    },
]


def _align_up(n: int, align: int = ALIGN) -> int:
    return (n + align - 1) // align * align


def quantize_q8_0(arr: np.ndarray) -> tuple[bytes, int]:
    """Quantizes a 2D float32 array [rows, cols] (cols % 32 == 0) into split-plane Q8_0."""
    f = np.ascontiguousarray(arr, dtype=np.float32)
    rows, cols = f.shape
    assert cols % BLOCK_SIZE == 0, f"q8_0 requires cols % 32 == 0, got {f.shape}"
    blocks = cols // BLOCK_SIZE
    grouped = f.reshape(rows * blocks, BLOCK_SIZE)
    max_abs = np.max(np.abs(grouped), axis=1)
    scales_f32 = max_abs / 127.0
    scales_f16 = scales_f32.astype(np.float16)
    scales_rt = scales_f16.astype(np.float32)
    inv = np.where(scales_rt > 0.0, 1.0 / scales_rt, 0.0)
    q = np.clip(np.rint(grouped * inv[:, None]), -127, 127).astype(np.int8)
    q_bytes = q.tobytes()
    s_bytes = scales_f16.astype("<f2").tobytes()
    scales_offset = _align_up(len(q_bytes))
    pad = b"\x00" * (scales_offset - len(q_bytes))
    return q_bytes + pad + s_bytes, scales_offset


def quantize_q4_0(arr: np.ndarray) -> tuple[bytes, int]:
    """Quantizes a 2D float32 array [rows, cols] (cols % 32 == 0) into split-plane Q4_0."""
    f = np.ascontiguousarray(arr, dtype=np.float32)
    rows, cols = f.shape
    assert cols % BLOCK_SIZE == 0, f"q4_0 requires cols % 32 == 0, got {f.shape}"
    blocks = cols // BLOCK_SIZE
    grouped = f.reshape(rows * blocks, BLOCK_SIZE)
    max_abs = np.max(np.abs(grouped), axis=1)
    scales_f32 = max_abs / 7.0
    scales_f16 = scales_f32.astype(np.float16)
    scales_rt = scales_f16.astype(np.float32)
    inv = np.where(scales_rt > 0.0, 1.0 / scales_rt, 0.0)
    # Signed range [-8, 7] shifted by +8 -> unsigned [0, 15]
    q = np.clip(np.rint(grouped * inv[:, None]), -8, 7).astype(np.int16) + 8
    q_u8 = q.astype(np.uint8)
    packed = (q_u8[:, 0::2] & 0x0F) | ((q_u8[:, 1::2] & 0x0F) << 4)
    q_bytes = packed.tobytes()
    s_bytes = scales_f16.astype("<f2").tobytes()
    scales_offset = _align_up(len(q_bytes))
    pad = b"\x00" * (scales_offset - len(q_bytes))
    return q_bytes + pad + s_bytes, scales_offset


def _should_quantize(name: str, arr: np.ndarray, quant: str) -> bool:
    if quant == "f32":
        return False
    if arr.ndim != 2:
        return False
    rows, cols = arr.shape
    if cols % BLOCK_SIZE != 0 or rows * cols < 4096:
        return False
    # Keep tiny heads and relational/stack bias tables in exact f32 for maximum precision
    if any(k in name for k in ("rel_bias", "stack_bias", "act_rel_bias", "pool_q", "val_fc2", "act_q_head", "abias.2")):
        return False
    return True


def _extract_folded_tensors(net: torch.nn.Module) -> tuple[str, dict[str, Any], dict[str, np.ndarray]]:
    """Extracts architecture metadata and folded float32 numpy tensors from a Tx, TxV2, or TxV3 module."""
    spec = dict(model_mod.arch_of(net))
    arch = spec.get("arch", "tx")
    raw_sd = net.state_dict()
    tensors: dict[str, np.ndarray] = {}
    skip: set[str] = set()

    emb = getattr(net, "emb", None)
    if isinstance(emb, model_mod.CardEmbV2):
        with torch.no_grad():
            folded = emb.table().detach().float().cpu().numpy()
        tensors["emb.emb_id"] = np.ascontiguousarray(folded, dtype=np.float32)
        skip.update({"emb.emb_id", "emb.text", "emb.norm.weight", "emb.w12.weight", "emb.w3.weight"})
    elif isinstance(emb, model_mod.CardEmb) and getattr(emb, "text", None) is not None:
        with torch.no_grad():
            folded = emb.table().detach().float().cpu().numpy()
        tensors["emb.weight"] = np.ascontiguousarray(folded, dtype=np.float32)
        skip.update({"emb.weight", "emb.text", "emb.proj"})
        spec.pop("text", None)

    for k, v in raw_sd.items():
        if (
            k in skip
            or k.startswith("emb.norm.")
            or k.startswith("emb.w12.")
            or k.startswith("emb.w3.")
            or k.startswith("aux.")
        ):
            continue
        tensors[k] = np.ascontiguousarray(v.detach().float().cpu().numpy(), dtype=np.float32)

    # Pre-average TxV3 stage-shared encoder biases so browser runtime needs zero per-layer averaging
    if arch == "txv3" and isinstance(net, model_mod.TxV3):
        half = max(1, len(net.blocks) // 2)
        for stage_name, grp in (("early", net.blocks[:half]), ("late", net.blocks[half:] if len(net.blocks) > half else net.blocks[:half])):
            sb = torch.stack([blk.stack_bias for blk in grp], dim=0).mean(dim=0).detach().float().cpu().numpy()
            tensors[f"v3.{stage_name}.stack_bias"] = np.ascontiguousarray(sb, dtype=np.float32)
            if grp[0].rel_bias is not None:
                rb = torch.stack([blk.rel_bias for blk in grp], dim=0).mean(dim=0).detach().float().cpu().numpy()
                tensors[f"v3.{stage_name}.rel_bias"] = np.ascontiguousarray(rb, dtype=np.float32)

    return arch, spec, tensors


def export_module_to_pmweb(
    net: torch.nn.Module,
    out_path: Path,
    quant: str = "q8_0",
    meta: dict[str, Any] | None = None,
) -> dict[str, Any]:
    """Exports a loaded PyTorch model (`Tx`, `TxV2`, `TxV3`) to a `.pmweb` file and returns file stats."""
    assert quant in ("f32", "q8_0", "q4_0"), f"unsupported quant={quant!r}"
    arch, spec, tensors = _extract_folded_tensors(net)

    entries: list[dict[str, Any]] = []
    chunks: list[bytes] = []
    offset = 0

    for name, arr in tensors.items():
        offset = _align_up(offset)
        if chunks:
            cur_len = sum(len(c) for c in chunks)
            if offset > cur_len:
                chunks.append(b"\x00" * (offset - cur_len))
        use_q = quant if _should_quantize(name, arr, quant) else "f32"
        if use_q == "q8_0":
            blob, scales_offset = quantize_q8_0(arr)
            entries.append({
                "name": name,
                "dtype": "q8_0",
                "shape": list(arr.shape),
                "offset": offset,
                "bytes": len(blob),
                "scalesOffset": scales_offset,
            })
        elif use_q == "q4_0":
            blob, scales_offset = quantize_q4_0(arr)
            entries.append({
                "name": name,
                "dtype": "q4_0",
                "shape": list(arr.shape),
                "offset": offset,
                "bytes": len(blob),
                "scalesOffset": scales_offset,
            })
        else:
            blob = np.ascontiguousarray(arr, dtype="<f4").tobytes()
            entries.append({
                "name": name,
                "dtype": "f32",
                "shape": list(arr.shape),
                "offset": offset,
                "bytes": len(blob),
            })
        chunks.append(blob)
        offset += len(blob)

    # Infer obsVersion cleanly from arch / feature dimensions
    ent_f = int(spec.get("ent_f", 0))
    if arch == "txv3" or ent_f >= 81:
        obs_version = 6
    elif arch == "txv2" or ent_f >= 77:
        obs_version = 5
    else:
        obs_version = 4

    header = {
        "format": "pmweb-v1",
        "arch": arch,
        "obsVersion": obs_version,
        "quant": quant,
        "cfg": spec,
        "meta": meta or {},
        "tensors": entries,
    }
    header_bytes = json.dumps(header, separators=(",", ":")).encode("utf-8")
    prefix = MAGIC + struct.pack("<III", FORMAT_VERSION, len(header_bytes), 0)
    arena_start = _align_up(len(prefix) + len(header_bytes))
    header_pad = b"\x00" * (arena_start - (len(prefix) + len(header_bytes)))

    out_path.parent.mkdir(parents=True, exist_ok=True)
    tmp_path = out_path.with_suffix(out_path.suffix + ".part")
    h = hashlib.sha256()
    total_bytes = 0
    with open(tmp_path, "wb") as fp:
        for part in (prefix, header_bytes, header_pad, *chunks):
            fp.write(part)
            h.update(part)
            total_bytes += len(part)
    os.replace(tmp_path, out_path)
    return {
        "path": str(out_path),
        "bytes": total_bytes,
        "sha256": h.hexdigest(),
        "arch": arch,
        "obsVersion": obs_version,
        "quant": quant,
        "tensors": len(entries),
    }


def load_checkpoint(ckpt_path: Path, cardtext_path: str | None = None) -> torch.nn.Module:
    """Loads a Playmat checkpoint directory (`arch.json` + `net.pt`) or `pmpt-v1` bundle on CPU."""
    if ckpt_path.is_dir():
        net = model_mod.load_dir(str(ckpt_path), "cpu", cardtext_path=cardtext_path)
    else:
        net = model_mod.load_bundle(str(ckpt_path), "cpu")
    net.eval()
    return net


def _download_hf_file(url: str, dst: Path) -> None:
    import urllib.request

    if dst.exists() and dst.stat().st_size > 0:
        return
    dst.parent.mkdir(parents=True, exist_ok=True)
    tmp = dst.with_suffix(dst.suffix + ".part")
    print(f"Downloading {url} -> {dst}", flush=True)
    urllib.request.urlretrieve(url, tmp)
    os.replace(tmp, dst)


def fetch_roster_from_hf(cache_dir: Path) -> Path:
    """Downloads the 5 canonical roster checkpoints (`arch.json` + `net.pt`) from Hugging Face."""
    for entry in BROWSER_ROSTER:
        ckpt = entry["checkpoint"]
        for fname in ("arch.json", "net.pt"):
            url = f"https://huggingface.co/{HF_REPO}/resolve/main/checkpoints/{ckpt}/{fname}"
            _download_hf_file(url, cache_dir / ckpt / fname)
    return cache_dir


def build_manifest(entries: list[dict[str, Any]], base_url: str = HF_RESOLVE_BASE) -> dict[str, Any]:
    return {
        "schema": "playmat-browser-ai-manifest-v1",
        "repo": HF_REPO,
        "updatedAt": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "baseUrl": base_url.rstrip("/"),
        "models": entries,
    }


def generate_parity_fixture(out_dir: Path) -> None:
    """Generates tiny synthetic Tx, TxV2, and TxV3 `.pmweb` models (f32 + q8_0 + q4_0) plus exact
    PyTorch forward-pass golden outputs for Rust `playmat-infer` unit tests."""
    torch.manual_seed(42)
    out_dir.mkdir(parents=True, exist_ok=True)

    # 1) Tiny TxV2 (d=64, 2 heads, 2 layers, ff=128, buckets=64, d_card=32, act_layers=1, pool_queries=4, val_bins=51)
    txv2 = model_mod.TxV2(
        d=64, heads=2, layers=2, ff=128, buckets=64, d_card=32,
        act_layers=1, pool_queries=4, val_bins=51,
        ent_f=model_mod.ENT_F_V5, act_f=model_mod.ACT_F_V5, glob_f=model_mod.GLOB_F_V5,
        rel=1, rel_k=3, act_ent=1, threat_dim=model_mod.BELIEF_META_F_V5, dueling_act_q=0,
        cardtext_path="__frozen__",
    ).eval()
    # Non-zero rel_bias and emb_id so relational bias & embeddings are thoroughly exercised
    with torch.no_grad():
        txv2.emb.emb_id.normal_(0.0, 0.25)
        txv2.rel_bias.normal_(0.0, 0.3)

    # 2) Tiny TxV3 (d=64, 2 heads, 2 layers, ff=128, buckets=64, d_card=32, act_layers=1, pool_queries=8, val_bins=51)
    txv3 = model_mod.TxV3(
        d=64, heads=2, layers=2, ff=128, buckets=64, d_card=32,
        act_layers=1, pool_queries=8, val_bins=51,
        ent_f=model_mod.ENT_F, act_f=model_mod.ACT_F, glob_f=model_mod.GLOB_F,
        rel=1, rel_k=3, act_ent=1, threat_dim=model_mod.BELIEF_META_F, dueling_act_q=1,
        cardtext_path="__frozen__",
    ).eval()
    with torch.no_grad():
        txv3.emb.emb_id.normal_(0.0, 0.25)
        for blk in txv3.blocks:
            blk.rel_bias.normal_(0.0, 0.3)
            blk.stack_bias.normal_(0.0, 0.2)
        for ab in txv3.act_blocks:
            ab.act_rel_bias.normal_(0.0, 0.25)
        txv3.trunk_ffn.w3.weight.normal_(0.0, 0.1)
        txv3.val_ffn.w3.weight.normal_(0.0, 0.1)

    for tag, net, ent_f, act_f, glob_f in (
        ("txv2", txv2, model_mod.ENT_F_V5, model_mod.ACT_F_V5, model_mod.GLOB_F_V5),
        ("txv3", txv3, model_mod.ENT_F, model_mod.ACT_F, model_mod.GLOB_F),
    ):
        for q in ("f32", "q8_0", "q4_0"):
            export_module_to_pmweb(net, out_dir / f"{tag}_{q}.pmweb", quant=q, meta={"id": f"test-{tag}-{q}"})

        B, NE, NA = 2, 5, 4
        b = {
            "glob": torch.randn(B, glob_f),
            "ent_ids": torch.randint(0, 64, (B, NE)),
            "ents": torch.randn(B, NE, ent_f),
            "ent_mask": torch.tensor([[True, True, True, True, False], [True, True, True, False, False]]),
            "ent_rel_idx": torch.tensor([
                [[1, 2, -1], [0, -1, -1], [1, -1, -1], [-1, -1, -1], [-1, -1, -1]],
                [[1, -1, -1], [2, -1, -1], [-1, -1, -1], [-1, -1, -1], [-1, -1, -1]],
            ], dtype=torch.long),
            "ent_rel_type": torch.tensor([
                [[1, 2, 0], [3, 0, 0], [4, 0, 0], [0, 0, 0], [0, 0, 0]],
                [[1, 0, 0], [2, 0, 0], [0, 0, 0], [0, 0, 0], [0, 0, 0]],
            ], dtype=torch.long),
            "act_ids": torch.randint(0, 64, (B, NA)),
            "acts": torch.randn(B, NA, act_f),
            "act_mask": torch.tensor([[True, True, True, False], [True, True, False, False]]),
            "act_ent_idx": torch.tensor([[0, 2, -1, -1], [1, -1, -1, -1]], dtype=torch.long),
        }
        # Mark entity 1 and 2 in batch 0 as stack items with distinct positions for TxV3 stack_bias coverage
        b["ents"][:, :, 3] = 0.0
        b["ents"][0, 1, 3] = 1.0
        b["ents"][0, 2, 3] = 1.0
        if ent_f > 56:
            b["ents"][0, 1, 56] = 1.0
            b["ents"][0, 2, 56] = 0.5

        with torch.no_grad():
            logits, v_raw, h, act_q = net.forward_with_act_q(b)
            v_logit = model_mod.hl_gauss_to_logit(v_raw)
            threat = net.threat_logits(h)

        golden = {
            "inputs": {k: v.tolist() for k, v in b.items()},
            "outputs": {
                "logits": logits.float().tolist(),
                "value_logit": v_logit.float().tolist(),
                "threat": threat.float().tolist(),
                "act_q": act_q.float().tolist(),
            },
        }
        with open(out_dir / f"{tag}_golden.json", "w", encoding="utf-8") as fp:
            json.dump(golden, fp)
    print(f"Wrote synthetic parity fixtures to {out_dir}")


def main() -> None:
    ap = argparse.ArgumentParser(description="Export Playmat checkpoints to browser `.pmweb` bundles")
    ap.add_argument("--ckpt", help="Single PyTorch checkpoint (.pt / .pmpt) to export")
    ap.add_argument("--out", help="Output .pmweb path (for --ckpt)")
    ap.add_argument("--quant", default="q8_0", choices=["f32", "q8_0", "q4_0"])
    ap.add_argument("--cardtext", default=None, help="Optional cardtext .npy path")
    ap.add_argument("--roster-dir", help="Directory containing the 5 roster checkpoint folders to export + manifest.json")
    ap.add_argument("--from-hf", action="store_true", help="Download the 5 canonical checkpoints directly from Hugging Face")
    ap.add_argument("--cache-dir", default="/tmp/playmat_hf_ckpts", help="Local download cache dir for --from-hf")
    ap.add_argument("--out-dir", default="browser_models", help="Output directory for --roster-dir / --from-hf")
    ap.add_argument("--publish-hf", action="store_true", help="Upload exported browser/ directory to Hugging Face")
    ap.add_argument("--gen-parity-fixture", help="Generate tiny synthetic TxV2/TxV3 parity fixtures into this dir")
    args = ap.parse_args()

    if args.gen_parity_fixture:
        generate_parity_fixture(Path(args.gen_parity_fixture))
        return

    if args.ckpt:
        if not args.out:
            ap.error("--out is required with --ckpt")
        net = load_checkpoint(Path(args.ckpt), args.cardtext)
        info = export_module_to_pmweb(net, Path(args.out), quant=args.quant)
        print(json.dumps(info, indent=2))
        return

    if args.from_hf or args.roster_dir:
        src = fetch_roster_from_hf(Path(args.cache_dir)) if args.from_hf else Path(args.roster_dir)
        dst = Path(args.out_dir)
        dst.mkdir(parents=True, exist_ok=True)
        manifest_models: list[dict[str, Any]] = []
        for entry in BROWSER_ROSTER:
            ckpt_dir = src / entry["checkpoint"]
            if not ckpt_dir.exists():
                print(f"[skip] missing checkpoint {ckpt_dir}", file=sys.stderr)
                continue
            print(f"Exporting {entry['id']} from {ckpt_dir}...", flush=True)
            net = load_checkpoint(ckpt_dir, args.cardtext)
            variants: dict[str, Any] = {}
            arch = ""
            obs_ver = 4
            for q in entry["quants"]:
                fname = f"{entry['id']}.{q}.pmweb"
                out_file = dst / fname
                info = export_module_to_pmweb(net, out_file, quant=q, meta={
                    "id": entry["id"],
                    "name": entry["name"],
                    "version": entry["version"],
                    "checkpoint": entry["checkpoint"],
                })
                arch = info["arch"]
                obs_ver = info["obsVersion"]
                variants[q] = {
                    "quant": q,
                    "file": fname,
                    "url": f"{HF_RESOLVE_BASE}/{fname}",
                    "sizeBytes": info["bytes"],
                    "sha256": info["sha256"],
                }
                print(f"  -> {fname}: {info['bytes'] / (1024 * 1024):.2f} MB (sha256 {info['sha256'][:12]}...)", flush=True)
            manifest_models.append({
                "id": entry["id"],
                "name": entry["name"],
                "version": entry["version"],
                "tier": entry["tier"],
                "arch": arch,
                "paramsM": entry["paramsM"],
                "buckets": entry["buckets"],
                "obsVersion": obs_ver,
                "sourceCheckpoint": entry["checkpoint"],
                "tagline": entry["tagline"],
                "recommendedFor": entry["recommendedFor"],
                "defaultQuant": entry["defaultQuant"],
                "defaultIters": entry["defaultIters"],
                "variants": variants,
            })
        manifest = build_manifest(manifest_models)
        manifest_path = dst / "manifest.json"
        manifest_path.write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
        print(f"Wrote {manifest_path} ({len(manifest_models)} models)")

        if args.publish_hf:
            from huggingface_hub import HfApi

            api = HfApi()
            api.upload_folder(
                folder_path=str(dst),
                path_in_repo="browser",
                repo_id=HF_REPO,
                repo_type="model",
                commit_message=f"Publish browser AI .pmweb bundles ({len(manifest_models)} models)",
            )
            print(f"Uploaded browser/ to https://huggingface.co/{HF_REPO}")
        return

    ap.print_help()


if __name__ == "__main__":
    main()
