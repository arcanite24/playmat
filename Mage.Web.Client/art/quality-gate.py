#!/usr/bin/env python3
"""
Automated Quality Gate for Playmat Atelier capsule machines and card treatments.

Checks every card's baked WebP assets for:
  - Dimensions (745x1040 base/layers, 372x520 FX/mask)
  - File size budgets
  - Non-blank contrast and blown-out / crushed exposure bounds
  - Selective foil masking (neither empty nor flooded across the whole card)
  - Genuine depth-map dynamic range
  - True RGBA alpha cutouts on fg/mg/vfx/frame planes (no opaque unkeyed rectangles)
  - Optional emissive channel checks for Living Ink ('neon') cards

Usage:
  python3 art/quality-gate.py --machine atelier-press [--set gilded-relics] [--only sol-ring]
  python3 art/quality-gate.py --manifest public/career-art/cardstyle/atelier-poc/manifest.json
"""
from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path
from typing import Any
from PIL import Image, ImageStat

VALID_CARD_SIZES = {(745, 1040), (1120, 1564)}
VALID_FX_SIZES = {(372, 520), (560, 782)}

MAX_BASE_KB = 460
WARN_BASE_KB = 360
MAX_FX_KB = 460
MAX_MASK_KB = 250
MAX_LAYER_KB = 460


def kb_of(path: Path) -> float:
    return path.stat().st_size / 1024.0


def channel_stats(img: Image.Image) -> dict[str, float]:
    stat = ImageStat.Stat(img)
    hist = img.histogram()
    total = max(1, sum(hist))
    lo, hi = img.getextrema()
    mean = stat.mean[0]
    std = stat.stddev[0]
    pct_high = sum(hist[200:]) * 100.0 / total
    pct_mid_hi = sum(hist[180:]) * 100.0 / total
    pct_white_clip = sum(hist[250:]) * 100.0 / total
    pct_black_clip = sum(hist[:6]) * 100.0 / total
    pct_opaque = sum(hist[24:]) * 100.0 / total
    pct_transparent = sum(hist[:12]) * 100.0 / total
    return {
        "min": float(lo),
        "max": float(hi),
        "range": float(hi - lo),
        "mean": float(mean),
        "mean_pct": float(mean * 100.0 / 255.0),
        "std": float(std),
        "pct_high": float(pct_high),
        "pct_mid_hi": float(pct_mid_hi),
        "pct_white_clip": float(pct_white_clip),
        "pct_black_clip": float(pct_black_clip),
        "pct_opaque": float(pct_opaque),
        "pct_transparent": float(pct_transparent),
    }


def check_card(
    item_id: str,
    card_name: str,
    slug: str,
    art_dir: Path,
    treatment: str,
    finish: str,
    layers: dict[str, Any],
) -> dict[str, Any]:
    errors: list[str] = []
    warnings: list[str] = []
    metrics: dict[str, Any] = {}

    base_path = art_dir / f"{slug}.webp"
    if not base_path.exists():
        errors.append(f"missing base image: {base_path.name}")
        return {
            "id": item_id,
            "card": card_name,
            "treatment": treatment,
            "finish": finish,
            "status": "FAIL",
            "errors": errors,
            "warnings": warnings,
            "metrics": metrics,
        }

    base_kb = kb_of(base_path)
    metrics["base_kb"] = round(base_kb, 1)
    with Image.open(base_path) as im:
        if im.size not in VALID_CARD_SIZES:
            errors.append(f"base size {im.size[0]}x{im.size[1]} not in {sorted(VALID_CARD_SIZES)}")
        luma = channel_stats(im.convert("L"))
        metrics["base_luma_std"] = round(luma["std"], 1)
        metrics["base_white_clip_pct"] = round(luma["pct_white_clip"], 1)
        if luma["std"] < 24.0 or luma["range"] < 120.0:
            errors.append(f"base contrast too flat (std={luma['std']:.1f}, range={luma['range']:.0f})")
        if luma["pct_white_clip"] > 28.0:
            errors.append(f"base highlights clipped ({luma['pct_white_clip']:.1f}% near-white)")
        elif luma["pct_white_clip"] > 18.0:
            warnings.append(f"bright highlights ({luma['pct_white_clip']:.1f}% near-white)")
        if luma["pct_black_clip"] > 56.0:
            warnings.append(f"heavy dark area ({luma['pct_black_clip']:.1f}% near-black)")

    if base_kb > MAX_BASE_KB:
        errors.append(f"base size {base_kb:.1f} KB exceeds {MAX_BASE_KB} KB budget")
    elif base_kb > WARN_BASE_KB:
        warnings.append(f"base size {base_kb:.1f} KB is close to {MAX_BASE_KB} KB cap")

    # FX channel-packed map (R=foil, G=depth, B=emissive, A=metal)
    expect_fx = bool(layers.get("fx")) or finish != "matte"
    fx_path = art_dir / f"{slug}.fx.webp"
    if expect_fx:
        if not fx_path.exists():
            if layers.get("fx"):
                errors.append(f"missing declared fx map: {fx_path.name}")
            else:
                warnings.append(f"no fx map for {finish} finish (will use GPU auto-mask)")
        else:
            fx_kb = kb_of(fx_path)
            metrics["fx_kb"] = round(fx_kb, 1)
            if fx_kb > MAX_FX_KB:
                errors.append(f"fx map {fx_kb:.1f} KB exceeds {MAX_FX_KB} KB")
            with Image.open(fx_path) as im:
                if im.size not in VALID_FX_SIZES:
                    errors.append(f"fx size {im.size[0]}x{im.size[1]} not in {sorted(VALID_FX_SIZES)}")
                fx_w, fx_h = im.size
                rgba = im.convert("RGBA")
                r_ch, g_ch, b_ch, _ = rgba.split()
                foil = channel_stats(r_ch)
                depth = channel_stats(g_ch)
                emissive = channel_stats(b_ch)
                metrics["foil_mean_pct"] = round(foil["mean_pct"], 1)
                metrics["depth_std"] = round(depth["std"], 1)
                metrics["depth_range"] = round(depth["range"], 0)
                if foil["mean_pct"] < 4.0:
                    errors.append(f"foil mask too empty (mean={foil['mean_pct']:.1f}%)")
                elif foil["mean_pct"] > 78.0:
                    errors.append(f"foil mask flooded (mean={foil['mean_pct']:.1f}%, should be selective)")
                elif foil["mean_pct"] > 68.0:
                    warnings.append(f"foil mask wide (mean={foil['mean_pct']:.1f}%)")

                if depth["std"] < 14.0 or depth["range"] < 100.0:
                    errors.append(f"depth map too flat (std={depth['std']:.1f}, range={depth['range']:.0f})")
                elif depth["std"] < 20.0:
                    warnings.append(f"subtle depth map (std={depth['std']:.1f})")

                # Hard elevation alignment gate for framed cards: rules text box must stay flat cardstock!
                if treatment in ("m15", "retro", "extended"):
                    rules_box = (int(fx_w * 0.14), int(fx_h * 0.64), int(fx_w * 0.86), int(fx_h * 0.86))
                    rules_depth = channel_stats(g_ch.crop(rules_box))
                    rules_emissive = channel_stats(b_ch.crop(rules_box))
                    metrics["rules_depth_std"] = round(rules_depth["std"], 1)
                    if rules_depth["std"] > 6.0:
                        errors.append(
                            f"rules-box elevation misaligned (depth std={rules_depth['std']:.1f} > 6.0)"
                        )
                    if rules_emissive["max"] > 24.0:
                        errors.append(
                            f"emissive bleed into rules box (max={rules_emissive['max']:.0f})"
                        )

                if finish == "neon":
                    metrics["emissive_hi_pct"] = round(emissive["pct_mid_hi"], 1)
                    if emissive["pct_mid_hi"] < 0.3:
                        errors.append(f"living ink finish has no emissive highlights ({emissive['pct_mid_hi']:.2f}%)")
                    elif emissive["pct_mid_hi"] > 45.0:
                        warnings.append(f"emissive mask very broad ({emissive['pct_mid_hi']:.1f}%)")

    # Dedicated CSS foil-mask
    if layers.get("foilMask"):
        mask_path = art_dir / f"{slug}.foil-mask.webp"
        if not mask_path.exists():
            errors.append(f"missing declared foil-mask: {mask_path.name}")
        else:
            mask_kb = kb_of(mask_path)
            metrics["mask_kb"] = round(mask_kb, 1)
            if mask_kb > MAX_MASK_KB:
                errors.append(f"foil-mask {mask_kb:.1f} KB exceeds {MAX_MASK_KB} KB")
            with Image.open(mask_path) as im:
                if im.size not in VALID_FX_SIZES:
                    errors.append(f"foil-mask size {im.size[0]}x{im.size[1]} not in {sorted(VALID_FX_SIZES)}")
                a_stats = channel_stats(im.convert("RGBA").getchannel("A"))
                if a_stats["min"] > 245 or a_stats["max"] < 120:
                    errors.append(f"foil-mask alpha invalid (min={a_stats['min']:.0f}, max={a_stats['max']:.0f})")

    # Transparent cutout layers: fg, mg, vfx
    cutout_rules = [
        ("fg", 5.0, 78.0),
        ("mg", 2.0, 86.0),
        ("vfx", 1.0, 75.0),
    ]
    for key, min_cov, max_cov in cutout_rules:
        if layers.get(key):
            layer_path = art_dir / f"{slug}.{key}.webp"
            if not layer_path.exists():
                errors.append(f"missing declared {key} layer: {layer_path.name}")
                continue
            l_kb = kb_of(layer_path)
            metrics[f"{key}_kb"] = round(l_kb, 1)
            if l_kb > MAX_LAYER_KB:
                warnings.append(f"{key} layer {l_kb:.1f} KB exceeds {MAX_LAYER_KB} KB target")
            with Image.open(layer_path) as im:
                if im.size not in VALID_CARD_SIZES:
                    errors.append(f"{key} size {im.size[0]}x{im.size[1]} not in {sorted(VALID_CARD_SIZES)}")
                a_stats = channel_stats(im.convert("RGBA").getchannel("A"))
                metrics[f"{key}_coverage_pct"] = round(a_stats["pct_opaque"], 1)
                if a_stats["min"] > 12:
                    errors.append(f"{key} lacks transparency (alpha min={a_stats['min']:.0f})")
                if a_stats["max"] < 200:
                    errors.append(f"{key} is nearly invisible (alpha max={a_stats['max']:.0f})")
                if a_stats["pct_opaque"] < min_cov:
                    errors.append(f"{key} coverage too sparse ({a_stats['pct_opaque']:.1f}% < {min_cov}%)")
                elif a_stats["pct_opaque"] > max_cov:
                    errors.append(f"{key} coverage too full ({a_stats['pct_opaque']:.1f}% > {max_cov}%)")

    # Background plane for Diorama
    if layers.get("bg"):
        bg_path = art_dir / f"{slug}.bg.webp"
        if not bg_path.exists():
            errors.append(f"missing declared bg layer: {bg_path.name}")
        else:
            bg_kb = kb_of(bg_path)
            metrics["bg_kb"] = round(bg_kb, 1)
            if bg_kb > MAX_LAYER_KB:
                warnings.append(f"bg layer {bg_kb:.1f} KB exceeds {MAX_LAYER_KB} KB target")
            with Image.open(bg_path) as im:
                if im.size not in VALID_CARD_SIZES:
                    errors.append(f"bg size {im.size[0]}x{im.size[1]} not in {sorted(VALID_CARD_SIZES)}")
                bg_luma = channel_stats(im.convert("L"))
                if bg_luma["std"] < 14.0:
                    errors.append(f"bg layer too flat (std={bg_luma['std']:.1f})")

    # Transparent-window frame overlay
    if layers.get("frame"):
        fr_path = art_dir / f"{slug}.frame.webp"
        if not fr_path.exists():
            errors.append(f"missing declared frame layer: {fr_path.name}")
        else:
            fr_kb = kb_of(fr_path)
            metrics["frame_kb"] = round(fr_kb, 1)
            with Image.open(fr_path) as im:
                if im.size not in VALID_CARD_SIZES:
                    errors.append(f"frame size {im.size[0]}x{im.size[1]} not in {sorted(VALID_CARD_SIZES)}")
                a_stats = channel_stats(im.convert("RGBA").getchannel("A"))
                metrics["frame_window_pct"] = round(a_stats["pct_transparent"], 1)
                if a_stats["pct_transparent"] < 18.0:
                    errors.append(f"frame art window not transparent ({a_stats['pct_transparent']:.1f}% clear)")
                if a_stats["pct_opaque"] < 8.0:
                    errors.append(f"frame has too little visible chrome ({a_stats['pct_opaque']:.1f}%)")

    status = "FAIL" if errors else ("WARN" if warnings else "PASS")
    return {
        "id": item_id,
        "card": card_name,
        "treatment": treatment,
        "finish": finish,
        "status": status,
        "errors": errors,
        "warnings": warnings,
        "metrics": metrics,
    }


def load_machine_targets(
    repo_root: Path,
    machine_id: str,
    set_filter: set[str] | None,
    only_filter: set[str] | None,
    check_sleeves: bool,
) -> tuple[list[dict[str, Any]], list[str]]:
    machine_path = repo_root / "Mage.Server/src/main/resources/career/machines" / f"{machine_id}.json"
    if not machine_path.exists():
        raise FileNotFoundError(f"Machine file not found: {machine_path}")
    data = json.loads(machine_path.read_text(encoding="utf-8"))
    public_art = repo_root / "Mage.Web.Client/public/career-art"
    targets: list[dict[str, Any]] = []
    sleeve_errors: list[str] = []

    for s in data.get("sets", []):
        set_id = s["id"]
        if set_filter and set_id not in set_filter:
            continue
        if check_sleeves:
            sleeve_path = public_art / "sleeve" / f"set-{set_id}.webp"
            if not sleeve_path.exists():
                sleeve_errors.append(f"missing set sleeve: sleeve/set-{set_id}.webp")
        for item in s.get("items", []):
            item_id = item["id"]
            slug = item_id[len(set_id) + 1 :] if item_id.startswith(set_id + "-") else item_id
            if only_filter and item_id not in only_filter and slug not in only_filter:
                continue
            targets.append(
                {
                    "id": item_id,
                    "card": item.get("card", item.get("name", item_id)),
                    "slug": slug,
                    "art_dir": public_art / "cardstyle" / set_id,
                    "treatment": item.get("treatment") or "full-art",
                    "finish": item.get("finish") or "matte",
                    "layers": item.get("layers") or {},
                }
            )
    return targets, sleeve_errors


def load_manifest_targets(manifest_path: Path, only_filter: set[str] | None) -> list[dict[str, Any]]:
    entries = json.loads(manifest_path.read_text(encoding="utf-8"))
    art_dir = manifest_path.parent
    targets: list[dict[str, Any]] = []
    for entry in entries:
        item_id = entry["id"]
        slug = entry["slug"]
        if only_filter and item_id not in only_filter and slug not in only_filter:
            continue
        targets.append(
            {
                "id": item_id,
                "card": entry.get("card", slug),
                "slug": slug,
                "art_dir": art_dir,
                "treatment": entry.get("treatment") or "full-art",
                "finish": entry.get("finish") or "matte",
                "layers": entry.get("layers") or {},
            }
        )
    return targets


def main() -> None:
    parser = argparse.ArgumentParser(description="Playmat Atelier card art quality gate.")
    src = parser.add_mutually_exclusive_group(required=True)
    src.add_argument("--machine", help="Machine id under Mage.Server/src/main/resources/career/machines/<id>.json")
    src.add_argument("--manifest", help="Path to a manifest.json next to baked WebP files")
    parser.add_argument("--set", help="Comma-separated set ids to check (with --machine)")
    parser.add_argument("--only", help="Comma-separated item ids or slugs to check")
    parser.add_argument("--strict-sleeves", action="store_true", help="Fail if set sleeves are missing")
    parser.add_argument("--report", help="Write JSON quality report to this file path")
    args = parser.parse_args()

    art_dir_root = Path(__file__).resolve().parent
    repo_root = art_dir_root.parent.parent
    set_filter = set(args.set.split(",")) if args.set else None
    only_filter = set(args.only.split(",")) if args.only else None

    sleeve_errors: list[str] = []
    if args.machine:
        targets, sleeve_errors = load_machine_targets(
            repo_root, args.machine, set_filter, only_filter, check_sleeves=args.strict_sleeves
        )
    else:
        targets = load_manifest_targets(Path(args.manifest).resolve(), only_filter)

    if not targets:
        print("No matching cards to validate.", file=sys.stderr)
        sys.exit(2)

    results = [
        check_card(
            t["id"],
            t["card"],
            t["slug"],
            t["art_dir"],
            t["treatment"],
            t["finish"],
            t["layers"],
        )
        for t in targets
    ]

    passed = sum(1 for r in results if r["status"] == "PASS")
    warned = sum(1 for r in results if r["status"] == "WARN")
    failed = sum(1 for r in results if r["status"] == "FAIL")

    print(f"{'STATUS':<6} {'CARD':<28} {'TREATMENT':<10} {'FINISH':<11} {'BASE':<8} {'FOIL%':<7} {'DEPTH':<7} DETAILS")
    print("-" * 108)
    for r in results:
        m = r["metrics"]
        base_str = f"{m.get('base_kb', 0):.0f}KB" if "base_kb" in m else "-"
        foil_str = f"{m.get('foil_mean_pct', 0):.0f}%" if "foil_mean_pct" in m else "-"
        depth_str = f"{m.get('depth_std', 0):.0f}" if "depth_std" in m else "-"
        notes = "; ".join(r["errors"] + [f"warn: {w}" for w in r["warnings"]]) or "ok"
        print(
            f"{r['status']:<6} {r['card'][:27]:<28} {r['treatment'][:9]:<10} {r['finish'][:10]:<11} "
            f"{base_str:<8} {foil_str:<7} {depth_str:<7} {notes}"
        )

    if sleeve_errors:
        print("\nSleeve gate errors:")
        for err in sleeve_errors:
            print(f"  - {err}")

    print(f"\nSummary: {passed} PASS, {warned} WARN, {failed} FAIL ({len(results)} checked)")

    if args.report:
        report_path = Path(args.report)
        report_path.parent.mkdir(parents=True, exist_ok=True)
        report_path.write_text(
            json.dumps(
                {
                    "passed": passed,
                    "warned": warned,
                    "failed": failed,
                    "sleeveErrors": sleeve_errors,
                    "results": results,
                },
                indent=2,
            ),
            encoding="utf-8",
        )

    if failed > 0 or sleeve_errors:
        sys.exit(1)


if __name__ == "__main__":
    main()
