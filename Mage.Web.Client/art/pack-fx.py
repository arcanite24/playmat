#!/usr/bin/env python3
"""
Pack rendered CardConjurer frames, Nano Banana 3 layers, and WaveSpeed SAM 3 / Depth maps
into optimized sibling WebP files for Playmat's CardFace & CardShaderStage renderers.

Outputs next to <out_dir>/<slug>.webp:
  - <slug>.webp            (745x1040 RGB WebP: primary card face)
  - <slug>.fx.webp         (372x520 RGBA lossless WebP: R=foil, G=depth, B=emissive, A=metal)
  - <slug>.foil-mask.webp  (372x520 RGBA WebP where Alpha=foil mask for CSS mask-image)
  - <slug>.fg.webp         (745x1040 RGBA WebP: pop-out / diorama foreground cutout, faded cleanly above rules box)
  - <slug>.bg.webp         (745x1040 RGB WebP: inpainted background plane for layered diorama)
  - <slug>.frame.webp      (745x1040 RGBA WebP: transparent-window vector frame for layered diorama)
"""
from __future__ import annotations

import argparse
from pathlib import Path
from PIL import Image, ImageChops, ImageDraw, ImageFilter, ImageOps, ImageStat

CARD_W, CARD_H = 1120, 1564
FX_W, FX_H = 560, 782
SD_CARD_W, SD_CARD_H = 745, 1040
SD_FX_W, SD_FX_H = 372, 520

# Exact CardConjurer art placement rect (x0, y0, w, h) and visible art window (wx0, wy0, wx1, wy1)
# normalized to [0..1] card coordinates. Verified to <= 3.5px mean RGB error against rendered cards.
FRAME_GEOMETRY = {
    "m15": {
        "art_rect": (0.0753, 0.1058, 0.8495, 0.4558),
        "window": (0.0753, 0.1110, 0.9247, 0.5560),
        "border_foil": False,
    },
    "retro": {
        "art_rect": (0.0887, 0.0981, 0.8280, 0.4442),
        "window": (0.1150, 0.1040, 0.8860, 0.5380),
        "border_foil": True,
    },
    "extended": {
        "art_rect": (0.0000, -0.1308, 1.0000, 0.9538),
        "window": (0.0000, 0.1080, 1.0000, 0.5620),
        "border_foil": False,
    },
    "borderless": {
        "art_rect": (0.0000, -0.0153, 1.0000, 0.9552),
        "window": (0.0000, 0.0000, 1.0000, 1.0000),
        "border_foil": False,
    },
    "popout": {
        "art_rect": (0.0000, -0.0153, 1.0000, 0.9552),
        "window": (0.0000, 0.0000, 1.0000, 1.0000),
        "border_foil": False,
    },
    "diorama": {
        "art_rect": (0.0000, -0.0153, 1.0000, 0.9552),
        "window": (0.0000, 0.0000, 1.0000, 1.0000),
        "border_foil": False,
    },
}


def resolved_art_rect(
    treatment: str,
    src_w: int,
    src_h: int,
    dst_w: int,
    dst_h: int,
) -> tuple[float, float, float, float]:
    """Return exact CardConjurer normalized art rect (x0, y0, w, h), preserving source aspect ratio for extended art."""
    geom = FRAME_GEOMETRY[treatment]
    ax0, ay0, aw, ah = geom["art_rect"]
    if treatment == "extended" and src_w > 0 and src_h > 0 and dst_w > 0 and dst_h > 0:
        # CardConjurer M15BoxTopper autoFitArt fits width=1.0 preserving native aspect ratio, centered at y=0.3453.
        aw = 1.0
        ah = aw * (src_h / src_w) * (dst_w / dst_h)
        if ah < 0.460:
            scale = 0.460 / ah
            aw *= scale
            ah *= scale
        ax0 = (1.0 - aw) * 0.5
        ay0 = 0.3453 - ah * 0.5
    return (ax0, ay0, aw, ah)


def project_art_layer(
    src_im: Image.Image,
    treatment: str,
    dst_w: int,
    dst_h: int,
    mode: str,
    fill_color: tuple[int, ...] = (0, 0, 0, 0),
) -> Image.Image:
    """Project an art-space RGB/RGBA layer (fg, mg, bg, vfx) into exact CardConjurer coordinates."""
    geom = FRAME_GEOMETRY.get(treatment)
    if not geom:
        return fit_cover(src_im, dst_w, dst_h, mode)
    ax0, ay0, aw, ah = resolved_art_rect(treatment, src_im.width, src_im.height, dst_w, dst_h)
    rw = max(1, int(round(aw * dst_w)))
    rh = max(1, int(round(ah * dst_h)))
    px0 = int(round(ax0 * dst_w))
    py0 = int(round(ay0 * dst_h))
    resized = src_im.convert(mode).resize((rw, rh), Image.Resampling.LANCZOS)
    canvas = Image.new(mode, (dst_w, dst_h), fill_color if mode == "RGBA" else fill_color[:3])
    canvas.paste(resized, (px0, py0))
    return canvas


def project_art_map(
    src_l: Image.Image,
    treatment: str,
    fill_value: int,
    scale_range: tuple[int, int] | None = None,
    fx_w: int = FX_W,
    fx_h: int = FX_H,
) -> Image.Image:
    """Project an art-space grayscale map cleanly into a framed card's CardConjurer art window."""
    geom = FRAME_GEOMETRY.get(treatment)
    if not geom:
        return fit_cover(src_l, fx_w, fx_h, "L")

    ax0, ay0, aw, ah = resolved_art_rect(treatment, src_l.width, src_l.height, fx_w, fx_h)
    wx0, wy0, wx1, wy1 = geom["window"]

    rw = max(1, int(round(aw * fx_w)))
    rh = max(1, int(round(ah * fx_h)))
    px0 = int(round(ax0 * fx_w))
    py0 = int(round(ay0 * fx_h))

    resized = src_l.convert("L").resize((rw, rh), Image.Resampling.LANCZOS)
    if scale_range is not None:
        lo_out, hi_out = scale_range
        resized = resized.point(lambda p: int(lo_out + (p / 255.0) * (hi_out - lo_out)))

    canvas = Image.new("L", (fx_w, fx_h), fill_value)
    art_layer = Image.new("L", (fx_w, fx_h), fill_value)
    art_layer.paste(resized, (px0, py0))

    # Crisp anti-aliased window mask so card frame, title bar, and rules box stay 100% flat/clean.
    win_mask = Image.new("L", (fx_w, fx_h), 0)
    draw = ImageDraw.Draw(win_mask)
    draw.rectangle(
        [int(round(wx0 * fx_w)), int(round(wy0 * fx_h)), int(round(wx1 * fx_w)), int(round(wy1 * fx_h))],
        fill=255,
    )
    win_mask = win_mask.filter(ImageFilter.GaussianBlur(radius=1.0))
    return Image.composite(art_layer, canvas, win_mask)


def add_retro_frame_foil(foil_l: Image.Image) -> Image.Image:
    """Add authentic 1997 Wizards subtle metallic border sheen (excluding outer black rim, art box, and rules box)."""
    border = Image.new("L", (FX_W, FX_H), 0)
    draw = ImageDraw.Draw(border)
    # Outer colored retro border
    draw.rectangle([int(FX_W * 0.055), int(FX_H * 0.042), int(FX_W * 0.945), int(FX_H * 0.955)], fill=82)
    # Punch out art window (handled by art's own selective foil mask)
    draw.rectangle([int(FX_W * 0.112), int(FX_H * 0.100), int(FX_W * 0.888), int(FX_H * 0.542)], fill=0)
    # Punch out parchment rules text box (stays matte readable paper)
    draw.rectangle([int(FX_W * 0.105), int(FX_H * 0.595), int(FX_W * 0.895), int(FX_H * 0.892)], fill=0)
    border = border.filter(ImageFilter.GaussianBlur(radius=1.0))
    return ImageChops.lighter(foil_l, border)


def stabilize_foil_mask(foil_l: Image.Image, ref_im: Image.Image, min_mean: float = 18.0, trim_border: bool = True) -> Image.Image:
    """Keep selective foil masks in a visible sweet spot without flooding the card or black borders."""
    mean = ImageStat.Stat(foil_l).mean[0]
    if mean >= min_mean:
        return foil_l
    # Dilate thin strokes and boost contrast if NB3 drew hairline highlights on black.
    boosted = foil_l.filter(ImageFilter.MaxFilter(5)).filter(ImageFilter.GaussianBlur(radius=1.5))
    lo, hi = boosted.getextrema()
    if hi > lo and hi > 20:
        boosted = ImageOps.autocontrast(boosted, cutoff=0)
    mean_after = ImageStat.Stat(boosted).mean[0]
    if mean_after >= min_mean:
        return boosted
    # Fallback blend: highlight metallic/bright accents from the matching reference image (at the mask's own size).
    mw, mh = foil_l.size
    ref_small = ref_im.resize((mw, mh), Image.Resampling.LANCZOS)
    luma = ref_small.convert("L")
    if trim_border:
        mx, my = int(mw * 0.045), int(mh * 0.045)
        interior = Image.new("L", (mw, mh), 0)
        interior.paste(255, (mx, my, mw - mx, mh - my))
    else:
        interior = Image.new("L", (mw, mh), 255)
    # Keep upper highlights (bright spells, metallic sheen, light sources)
    hi_luma = luma.point(lambda p: 0 if p < 125 else min(255, int((p - 125) * 2.1)))
    hi_luma = ImageChops.multiply(hi_luma, interior).filter(ImageFilter.GaussianBlur(radius=1.2))
    out = ImageChops.lighter(boosted, hi_luma)
    if ImageStat.Stat(out).mean[0] >= min_mean:
        return out
    # For very dark moody paintings (e.g. nocturnal/obsidian scenes), adaptively extract the artwork's
    # brightest ~32% luminance accents scaled to its 98th percentile so selective foil catches glowing magic & metal.
    hist = luma.histogram()
    total = max(1, sum(hist))
    acc = 0
    thresh = 60
    hi_p = 220
    found_hi = False
    for level in range(255, -1, -1):
        acc += hist[level]
        if not found_hi and acc >= total * 0.02:
            hi_p = max(90, level)
            found_hi = True
        if acc >= total * 0.34:
            thresh = max(20, min(level, hi_p - 28))
            break
    span = max(24.0, float(hi_p - thresh))
    dark_hi = luma.point(lambda p: 0 if p < thresh else min(255, int(((p - thresh) / span) * 255.0)))
    dark_hi = ImageChops.multiply(dark_hi, interior).filter(ImageFilter.GaussianBlur(radius=1.2))
    return ImageChops.lighter(out, dark_hi)


def stabilize_emissive_mask(emissive_l: Image.Image) -> Image.Image:
    """Preserve sharp emissive cores while widening razor-thin 1px arcs so Living Ink blooms visibly."""
    hist = emissive_l.histogram()
    total = max(1, sum(hist))
    pct_hi = sum(hist[180:]) * 100.0 / total
    if pct_hi >= 0.8 or emissive_l.getextrema()[1] < 40:
        return emissive_l
    widened = emissive_l.filter(ImageFilter.MaxFilter(5)).filter(ImageFilter.GaussianBlur(radius=1.2))
    widened = ImageOps.autocontrast(widened, cutoff=0)
    return ImageChops.lighter(emissive_l, widened)


def fit_cover(im: Image.Image, w: int, h: int, mode: str = "RGB") -> Image.Image:
    im = ImageOps.exif_transpose(im).convert(mode)
    return ImageOps.fit(im, (w, h), method=Image.Resampling.LANCZOS, centering=(0.5, 0.5))


def chroma_to_alpha(im: Image.Image) -> Image.Image:
    """If an isolated foreground image is opaque with a magenta (#ff00ff) or solid corner backdrop, key it to RGBA."""
    rgba = im.convert("RGBA")
    alpha = rgba.getchannel("A")
    extrema = alpha.getextrema()
    if extrema and extrema[0] < 245:
        # Already has genuine native transparency (e.g. Nano Banana 3 RGBA or SAM 3 cutout)
        return rgba

    px = rgba.load()
    w, h = rgba.size
    corners = [px[2, 2], px[w - 3, 2], px[2, h - 3], px[w - 3, h - 3]]
    bg_r = sum(c[0] for c in corners) / 4.0
    bg_g = sum(c[1] for c in corners) / 4.0
    bg_b = sum(c[2] for c in corners) / 4.0

    # Key distance from corner background color with soft anti-aliased edge ramp
    out = rgba.copy()
    opx = out.load()
    is_magenta = bg_r > 180 and bg_b > 180 and bg_g < 100
    for y in range(h):
        for x in range(w):
            r, g, b, _ = opx[x, y]
            dist = ((r - bg_r) ** 2 + (g - bg_g) ** 2 + (b - bg_b) ** 2) ** 0.5
            if is_magenta:
                # Despill purple fringe on edges
                if dist < 52:
                    a = 0
                elif dist < 115:
                    a = int(255 * (dist - 52) / (115 - 52))
                    r = min(r, int(g + (r - g) * 0.45))
                    b = min(b, int(g + (b - g) * 0.45))
                else:
                    a = 255
            else:
                if dist < 26:
                    a = 0
                elif dist < 64:
                    a = int(255 * (dist - 26) / (64 - 26))
                else:
                    a = 255
            opx[x, y] = (r, g, b, a)
    return out


def fade_below_artbox(rgba: Image.Image, fade_start: float = 0.55, fade_end: float = 0.66) -> Image.Image:
    """Smoothly fade a pop-out foreground cutout to transparent before the rules text box."""
    w, h = rgba.size
    grad = Image.new("L", (1, h), 255)
    y0 = int(h * fade_start)
    y1 = int(h * fade_end)
    gpx = grad.load()
    for y in range(h):
        if y <= y0:
            v = 255
        elif y >= y1:
            v = 0
        else:
            v = int(255 * (1.0 - (y - y0) / max(1, y1 - y0)))
        gpx[0, y] = v
    grad = grad.resize((w, h), Image.Resampling.BILINEAR)
    r, g, b, a = rgba.split()
    faded_a = ImageChops.multiply(a, grad)
    # If the hero subject is positioned low in the frame (e.g. standing on a lower hill),
    # soften the fade window slightly downward so the subject stays visible in 3D diorama mode.
    hist = faded_a.histogram()
    cov = sum(hist[24:]) * 100.0 / max(1, sum(hist))
    if cov < 5.5 and fade_start < 0.70:
        return fade_below_artbox(rgba, fade_start=0.68, fade_end=0.84)
    return Image.merge("RGBA", (r, g, b, faded_a))


def sharpen_if_upscaled(im: Image.Image, src_w: int, dst_w: int) -> Image.Image:
    """Apply subtle painterly sharpening to RGB channels only when upscaling source art."""
    if src_w >= dst_w:
        return im
    if im.mode == "RGBA":
        r, g, b, a = im.split()
        rgb = Image.merge("RGB", (r, g, b)).filter(ImageFilter.UnsharpMask(radius=1.0, percent=48, threshold=2))
        r2, g2, b2 = rgb.split()
        return Image.merge("RGBA", (r2, g2, b2, a))
    return im.filter(ImageFilter.UnsharpMask(radius=1.0, percent=48, threshold=2))


def pack_card(args: argparse.Namespace) -> None:
    out_dir = Path(args.out_dir)
    out_dir.mkdir(parents=True, exist_ok=True)
    slug = args.slug
    card_w, card_h = (SD_CARD_W, SD_CARD_H) if args.sd else (CARD_W, CARD_H)
    fx_w, fx_h = (SD_FX_W, SD_FX_H) if args.sd else (FX_W, FX_H)

    # 1. Base card face
    base_src = Image.open(args.base)
    base_im = sharpen_if_upscaled(fit_cover(base_src, card_w, card_h, "RGB"), base_src.width, card_w)
    base_path = out_dir / f"{slug}.webp"
    base_im.save(base_path, format="WEBP", quality=88, method=5)

    # 2. Optional channel-packed FX map + CSS foil-mask
    treatment = (args.treatment or "").lower()
    use_art_space = bool(args.art_space and treatment in FRAME_GEOMETRY)

    if args.foil_mask or args.depth or args.emissive:
        if args.foil_mask and Path(args.foil_mask).exists():
            raw_foil = Image.open(args.foil_mask).convert("L")
            if use_art_space:
                # Stabilize thin strokes in native art space before projecting into the card window.
                # NEVER fall back to the full framed card (which would shrink the rules box into the art window!).
                art_min = 34.0 if treatment in ("m15", "retro") else 24.0
                if args.art_source and Path(args.art_source).exists():
                    art_ref = Image.open(args.art_source).convert("RGB")
                else:
                    wx0, wy0, wx1, wy1 = FRAME_GEOMETRY[treatment]["window"]
                    art_ref = base_im.crop((
                        int(round(wx0 * base_im.width)),
                        int(round(wy0 * base_im.height)),
                        int(round(wx1 * base_im.width)),
                        int(round(wy1 * base_im.height)),
                    ))
                # Downscale preserving native aspect ratio to ~fx_w wide so MaxFilter radius stays consistent.
                scale = fx_w / max(1, raw_foil.width)
                norm_foil = raw_foil.resize((fx_w, max(1, int(round(raw_foil.height * scale)))), Image.Resampling.LANCZOS)
                norm_foil = stabilize_foil_mask(norm_foil, art_ref, min_mean=art_min, trim_border=False)
                foil_l = project_art_map(norm_foil, treatment, fill_value=0, fx_w=fx_w, fx_h=fx_h)
                if FRAME_GEOMETRY[treatment]["border_foil"]:
                    foil_l = add_retro_frame_foil(foil_l)
            else:
                foil_l = stabilize_foil_mask(fit_cover(raw_foil, fx_w, fx_h, "L"), base_im)
        else:
            foil_l = Image.new("L", (fx_w, fx_h), 210)

        if args.depth and Path(args.depth).exists():
            raw_depth = Image.open(args.depth).convert("L")
            if use_art_space:
                # Cardstock frame sits flat at 180; recessed art window ranges smoothly 28..212
                depth_l = project_art_map(raw_depth, treatment, fill_value=180, scale_range=(28, 212), fx_w=fx_w, fx_h=fx_h).filter(ImageFilter.GaussianBlur(radius=1.0))
            else:
                depth_l = fit_cover(raw_depth, fx_w, fx_h, "L").filter(ImageFilter.GaussianBlur(radius=1.2))
        else:
            depth_l = Image.new("L", (fx_w, fx_h), 180 if use_art_space else 128)

        if args.emissive and Path(args.emissive).exists():
            raw_emissive = Image.open(args.emissive).convert("L")
            if use_art_space:
                scale = fx_w / max(1, raw_emissive.width)
                norm_em = raw_emissive.resize((fx_w, max(1, int(round(raw_emissive.height * scale)))), Image.Resampling.LANCZOS)
                norm_em = stabilize_emissive_mask(norm_em)
                emissive_l = project_art_map(norm_em, treatment, fill_value=0, fx_w=fx_w, fx_h=fx_h)
            else:
                emissive_l = stabilize_emissive_mask(fit_cover(raw_emissive, fx_w, fx_h, "L"))
        else:
            emissive_l = Image.new("L", (fx_w, fx_h), 0)

        # Metallicity channel derived from foil mask high values
        metal_l = foil_l.point(lambda p: min(255, int(p * 0.85 + 32)))
        fx_rgba = Image.merge("RGBA", (foil_l, depth_l, emissive_l, metal_l))
        fx_rgba.save(out_dir / f"{slug}.fx.webp", format="WEBP", lossless=True, method=4)

        # Dedicated alpha-mask WebP for zero-JS CSS Tier-1 board masking
        white = Image.new("L", (fx_w, fx_h), 255)
        css_mask = Image.merge("RGBA", (white, white, white, foil_l))
        css_mask.save(out_dir / f"{slug}.foil-mask.webp", format="WEBP", quality=78, alpha_quality=78, method=4)

    # 3. Optional foreground cutout (Pop-Out / Diorama)
    if args.fg and Path(args.fg).exists():
        fg_src = Image.open(args.fg)
        fg_raw = chroma_to_alpha(fg_src)
        fg_proj = project_art_layer(fg_raw, treatment, card_w, card_h, "RGBA", (0, 0, 0, 0)) if use_art_space else fit_cover(fg_raw, card_w, card_h, "RGBA")
        fg_fit = sharpen_if_upscaled(fg_proj, fg_src.width, card_w)
        if args.fade_rules:
            fg_fit = fade_below_artbox(fg_fit)
        fg_fit.save(out_dir / f"{slug}.fg.webp", format="WEBP", quality=92, method=5)

    # 4. Optional Diorama background, midground, floating VFX, and transparent frame
    if args.bg and Path(args.bg).exists():
        bg_src = Image.open(args.bg)
        bg_proj = project_art_layer(bg_src, treatment, card_w, card_h, "RGB", (6, 6, 8)) if use_art_space else fit_cover(bg_src, card_w, card_h, "RGB")
        bg_fit = sharpen_if_upscaled(bg_proj, bg_src.width, card_w)
        bg_fit.save(out_dir / f"{slug}.bg.webp", format="WEBP", quality=89, method=5)

    if args.mg and Path(args.mg).exists():
        mg_src = Image.open(args.mg)
        mg_raw = chroma_to_alpha(mg_src)
        mg_proj = project_art_layer(mg_raw, treatment, card_w, card_h, "RGBA", (0, 0, 0, 0)) if use_art_space else fit_cover(mg_raw, card_w, card_h, "RGBA")
        mg_fit = sharpen_if_upscaled(mg_proj, mg_src.width, card_w)
        mg_fit.save(out_dir / f"{slug}.mg.webp", format="WEBP", quality=90, method=5)

    if args.vfx and Path(args.vfx).exists():
        vfx_raw = chroma_to_alpha(Image.open(args.vfx))
        vfx_fit = project_art_layer(vfx_raw, treatment, card_w, card_h, "RGBA", (0, 0, 0, 0)) if use_art_space else fit_cover(vfx_raw, card_w, card_h, "RGBA")
        vfx_fit.save(out_dir / f"{slug}.vfx.webp", format="WEBP", quality=76, alpha_quality=68, method=5)

    if args.frame and Path(args.frame).exists():
        fr_fit = fit_cover(Image.open(args.frame), card_w, card_h, "RGBA")
        fr_fit.save(out_dir / f"{slug}.frame.webp", format="WEBP", quality=92, method=5)

    print(f"Packed {slug} ({card_w}x{card_h}) -> {out_dir}")


def main() -> None:
    p = argparse.ArgumentParser(description="Pack treated card art layers into WebP assets.")
    p.add_argument("--slug", required=True)
    p.add_argument("--out-dir", required=True)
    p.add_argument("--base", required=True)
    p.add_argument("--foil-mask")
    p.add_argument("--depth")
    p.add_argument("--emissive")
    p.add_argument("--fg")
    p.add_argument("--mg")
    p.add_argument("--bg")
    p.add_argument("--vfx")
    p.add_argument("--frame")
    p.add_argument("--treatment", default="", help="Card treatment (m15, retro, extended, borderless, popout, diorama)")
    p.add_argument("--art-space", action="store_true", help="Project art-space depth/foil/emissive maps into exact CardConjurer art window")
    p.add_argument("--art-source", help="Optional raw art path for art-space mask stabilization")
    p.add_argument("--fade-rules", action="store_true", help="Fade fg alpha cleanly before the rules box")
    p.add_argument("--sd", action="store_true", help="Pack at legacy 745x1040 / 372x520 instead of HD 1120x1564 / 560x782")
    pack_card(p.parse_args())


if __name__ == "__main__":
    main()
