#!/usr/bin/env python3
"""
Zero-cost local heuristic fallback for depth, selective foil, emissive, foreground cutout,
and inpainted-backdrop approximation when WaveSpeed / Nano Banana 3 API keys are unavailable.
WaveSpeed SAM 3 + Depth Anything v3 + Nano Banana 3 remain the primary production backends.
"""
from __future__ import annotations

import argparse
import math
from pathlib import Path
from PIL import Image, ImageChops, ImageFilter, ImageOps


def build_depth(rgb: Image.Image) -> Image.Image:
    """Smooth subject-centered + edge-contrast relative depth map."""
    w, h = rgb.size
    edges = rgb.convert("L").filter(ImageFilter.FIND_EDGES).filter(ImageFilter.GaussianBlur(radius=14))
    luma = rgb.convert("L").filter(ImageFilter.GaussianBlur(radius=10))
    rad = Image.new("L", (w, h), 0)
    rpx = rad.load()
    cx, cy = w * 0.5, h * 0.42
    rx, ry = w * 0.52, h * 0.48
    for y in range(h):
        dy = (y - cy) / ry
        for x in range(w):
            dx = (x - cx) / rx
            d = max(0.0, 1.0 - math.sqrt(dx * dx + dy * dy))
            rpx[x, y] = int(min(255, max(0, (d ** 0.75) * 235 + 20)))
    combined = ImageChops.blend(rad, luma, 0.25)
    combined = ImageChops.lighter(combined, edges.point(lambda p: min(255, int(p * 1.1))))
    return combined.filter(ImageFilter.GaussianBlur(radius=8))


def build_foil_mask(rgb: Image.Image) -> Image.Image:
    """Selective highlight + saturation foil mask so bright/metallic/magical regions catch foil."""
    hsv = rgb.convert("HSV")
    _, s, v = hsv.split()
    hi = v.point(lambda p: 0 if p < 95 else min(255, int((p - 95) * 1.8)))
    sat = s.point(lambda p: 0 if p < 70 else min(255, int((p - 70) * 1.3)))
    mask = ImageChops.lighter(hi, ImageChops.multiply(sat, v))
    return mask.filter(ImageFilter.GaussianBlur(radius=2.2))


def build_emissive_mask(rgb: Image.Image) -> Image.Image:
    """Strict high-luminance core mask for Living Ink / Neon glow."""
    luma = rgb.convert("L")
    core = luma.point(lambda p: 0 if p < 180 else min(255, int((p - 180) * 3.4)))
    return core.filter(ImageFilter.GaussianBlur(radius=3.0))


def build_fg_and_bg(rgb: Image.Image) -> tuple[Image.Image, Image.Image]:
    """Soft subject cutout + blurred backdrop approximation for local offline testing."""
    w, h = rgb.size
    hsv = rgb.convert("HSV")
    _, s, v = hsv.split()
    edges = rgb.convert("L").filter(ImageFilter.FIND_EDGES).filter(ImageFilter.GaussianBlur(radius=6))
    alpha = Image.new("L", (w, h), 0)
    apx = alpha.load()
    epx = edges.load()
    spx = s.load()
    vpx = v.load()
    cx, cy = w * 0.5, h * 0.34
    rx, ry = w * 0.36, h * 0.32
    for y in range(h):
        dy = (y - cy) / ry
        for x in range(w):
            dx = (x - cx) / rx
            dist = math.sqrt(dx * dx + dy * dy)
            core = max(0.0, 1.0 - max(0.0, dist - 0.38) / 0.62)
            sal = min(1.0, (epx[x, y] / 120.0) * 0.45 + (spx[x, y] / 255.0) * 0.3 + (vpx[x, y] / 255.0) * 0.25)
            val = core * (0.65 + 0.55 * sal)
            if y > int(h * 0.56):
                val = 0.0
            a = 0 if val < 0.28 else min(255, int((val - 0.28) / 0.42 * 255))
            apx[x, y] = a
    alpha = alpha.filter(ImageFilter.GaussianBlur(radius=2.0))
    fg = rgb.convert("RGBA")
    fg.putalpha(alpha)

    bg = rgb.filter(ImageFilter.GaussianBlur(radius=14))
    bg = ImageChops.blend(rgb, bg, 0.72)
    return fg, bg


def main() -> None:
    p = argparse.ArgumentParser()
    p.add_argument("--input", required=True)
    p.add_argument("--out-dir", required=True)
    p.add_argument("--tasks", required=True)
    args = p.parse_args()

    out_dir = Path(args.out_dir)
    out_dir.mkdir(parents=True, exist_ok=True)
    rgb = ImageOps.exif_transpose(Image.open(args.input)).convert("RGB")
    tasks = [t.strip() for t in args.tasks.split(",") if t.strip()]

    if "depth" in tasks:
        build_depth(rgb).save(out_dir / "depth.png", format="PNG")
    if "foil" in tasks:
        build_foil_mask(rgb).save(out_dir / "foil_mask.png", format="PNG")
    if "emissive" in tasks:
        build_emissive_mask(rgb).save(out_dir / "emissive_mask.png", format="PNG")
    if "fg" in tasks or "bg" in tasks:
        fg, bg = build_fg_and_bg(rgb)
        if "fg" in tasks:
            fg.save(out_dir / "fg_raw.png", format="PNG")
        if "bg" in tasks:
            bg.save(out_dir / "bg_raw.png", format="PNG")


if __name__ == "__main__":
    main()
