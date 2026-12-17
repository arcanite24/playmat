#!/usr/bin/env python3
"""Builds the Playmat site's Updates & Announcements section (site/updates/).

Reads Markdown posts with YAML-like frontmatter from site/updates/posts/*.md
(supporting standard Markdown, embedded images, and raw HTML blocks such as
bento grids) and generates:

  - site/updates/index.html        (featured latest bento + archive stream)
  - site/updates/<slug>/index.html (full standalone post page)
  - site/updates/feed.xml          (Atom 1.0 feed)

Zero external dependencies (Python 3 standard library only). Run locally or in
.github/workflows/site.yml before GitHub Pages deploys:

    python3 ops/site/build_updates.py
"""
from __future__ import annotations

import datetime as dt
import html
import json
import os
import pathlib
import posixpath
import re
import shutil
import struct
import sys
from dataclasses import dataclass, field


ROOT = pathlib.Path(__file__).resolve().parents[2]
SITE_DIR = ROOT / "site"
UPDATES_DIR = SITE_DIR / "updates"
POSTS_DIR = UPDATES_DIR / "posts"
APP_UPDATES_DIR = ROOT / "Mage.Web.Client" / "public" / "updates"
BASE_URL = "https://arcanite24.github.io/playmat"
DISCORD_URL = "https://discord.gg/SFQKFrTvww"
DISCORD_SVG = (
    '<svg class="upd-discord-icon" width="18" height="18" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">'
    '<path d="M20.317 4.37a19.79 19.79 0 0 0-4.885-1.515.074.074 0 0 0-.079.037c-.21.375-.444.864-.608 1.25a18.27 18.27 0 0 0-5.487 0 '
    '12.64 12.64 0 0 0-.617-1.25.077.077 0 0 0-.079-.037A19.736 19.736 0 0 0 3.677 4.37a.07.07 0 0 0-.032.027C.533 9.046-.32 13.58.099 18.057a.082.082 0 0 0 .031.057 '
    '19.9 19.9 0 0 0 5.993 3.03.078.078 0 0 0 .084-.028c.462-.63.874-1.295 1.226-1.994.021-.041.001-.09-.041-.106a13.107 13.107 0 0 1-1.872-.892.077.077 0 0 1-.008-.128 '
    '10.2 10.2 0 0 0 .372-.292.074.074 0 0 1 .077-.01c3.928 1.793 8.18 1.793 12.062 0a.074.074 0 0 1 .078.01c.12.098.246.198.373.292a.077.077 0 0 1-.006.127 '
    '12.299 12.299 0 0 1-1.873.892.077.077 0 0 0-.041.107c.36.698.772 1.362 1.225 1.993a.076.076 0 0 0 .084.028 19.839 19.839 0 0 0 6.002-3.03.077.077 0 0 0 .032-.054 '
    'c.5-5.177-.838-9.674-3.549-13.66a.061.061 0 0 0-.031-.028zM8.02 15.33c-1.183 0-2.157-1.085-2.157-2.419 0-1.333.956-2.419 2.157-2.419 1.21 0 2.176 1.096 2.157 2.42 '
    '0 1.333-.956 2.418-2.157 2.418zm7.975 0c-1.183 0-2.157-1.085-2.157-2.419 0-1.333.955-2.419 2.157-2.419 1.21 0 2.176 1.096 2.157 2.42 0 1.333-.946 2.418-2.157 2.418z"/>'
    "</svg>"
)

BLOCK_HTML_TAGS = {
    "article", "aside", "blockquote", "details", "dialog", "div", "dl",
    "fieldset", "figcaption", "figure", "footer", "form", "h1", "h2", "h3",
    "h4", "h5", "h6", "header", "hgroup", "hr", "iframe", "main", "nav",
    "ol", "p", "picture", "pre", "section", "style", "summary", "table",
    "ul", "video",
}
VOID_HTML_TAGS = {
    "area", "base", "br", "col", "embed", "hr", "img", "input",
    "link", "meta", "param", "source", "track", "wbr",
}


@dataclass
class Post:
    slug: str
    title: str
    date: str
    tag: str
    summary: str
    version: str = ""
    hero: str = ""
    hero_alt: str = ""
    hero_fit: str = "cover"
    source_path: pathlib.Path = field(default_factory=pathlib.Path)
    body_md: str = ""
    body_html: str = ""
    bento_preview_html: str = ""
    app_body_html: str = ""
    app_bento_html: str = ""
    app_hero: str = ""


def parse_frontmatter(raw: str, path: pathlib.Path) -> tuple[dict[str, str], str]:
    text = raw.replace("\r\n", "\n")
    if not text.startswith("---\n"):
        raise ValueError(f"{path}: missing YAML frontmatter starting with '---'")
    end = text.find("\n---\n", 4)
    if end == -1:
        raise ValueError(f"{path}: unterminated frontmatter block")
    meta: dict[str, str] = {}
    for line in text[4:end].splitlines():
        stripped = line.strip()
        if not stripped or stripped.startswith("#"):
            continue
        if ":" not in stripped:
            continue
        key, val = stripped.split(":", 1)
        val = val.strip()
        if len(val) >= 2 and val[0] == val[-1] and val[0] in ("'", '"'):
            val = val[1:-1]
        meta[key.strip().lower()] = val
    return meta, text[end + 5:].lstrip("\n")


def slugify(text: str) -> str:
    clean = re.sub(r"<[^>]+>", "", text)
    clean = re.sub(r"[^a-zA-Z0-9]+", "-", clean).strip("-").lower()
    return clean or "section"


def image_dimensions(path: pathlib.Path) -> tuple[int, int] | None:
    if not path.is_file():
        return None
    try:
        data = path.read_bytes()
    except OSError:
        return None
    # WebP (VP8X, VP8, VP8L)
    if len(data) >= 30 and data[:4] == b"RIFF" and data[8:12] == b"WEBP":
        chunk = data[12:16]
        if chunk == b"VP8X" and len(data) >= 30:
            w = 1 + int.from_bytes(data[24:27], "little")
            h = 1 + int.from_bytes(data[27:30], "little")
            return w, h
        if chunk == b"VP8 " and len(data) >= 30:
            w, h = struct.unpack("<HH", data[26:30])
            return w & 0x3FFF, h & 0x3FFF
        if chunk == b"VP8L" and len(data) >= 25:
            bits = int.from_bytes(data[21:25], "little")
            return (bits & 0x3FFF) + 1, ((bits >> 14) & 0x3FFF) + 1
    # PNG
    if len(data) >= 24 and data[:8] == b"\x89PNG\r\n\x1a\n":
        w, h = struct.unpack(">II", data[16:24])
        return w, h
    # JPEG
    if len(data) >= 4 and data[:2] == b"\xff\xd8":
        i = 2
        while i + 9 < len(data):
            if data[i] != 0xFF:
                i += 1
                continue
            marker = data[i + 1]
            if marker in (0xC0, 0xC1, 0xC2):
                h, w = struct.unpack(">HH", data[i + 5:i + 9])
                return w, h
            if marker in (0xD8, 0xD9, 0x01) or 0xD0 <= marker <= 0xD7:
                i += 2
                continue
            seg_len = struct.unpack(">H", data[i + 2:i + 4])[0]
            if seg_len < 2:
                break
            i += 2 + seg_len
    return None


def resolve_local_asset(src: str, base_dir: pathlib.Path = UPDATES_DIR) -> pathlib.Path | None:
    if src.startswith(("http://", "https://", "data:", "//", "#")):
        return None
    clean = src.split("?", 1)[0].split("#", 1)[0]
    candidate = (base_dir / clean).resolve()
    try:
        candidate.relative_to(SITE_DIR.resolve())
    except ValueError:
        return None
    return candidate


def adjust_rel_url(url: str, depth_prefix: str) -> str:
    if not depth_prefix or url.startswith(("http://", "https://", "mailto:", "data:", "#", "/", "//")):
        return url
    return depth_prefix + url


def enhance_img_tags(fragment: str, depth_prefix: str, lcp_budget: list[int], asset_base: pathlib.Path = UPDATES_DIR) -> str:
    def repl(match: re.Match[str]) -> str:
        attrs = match.group(1)
        src_m = re.search(r'\bsrc=(["\'])([^"\']+)\1', attrs)
        if not src_m:
            return match.group(0)
        orig_src = src_m.group(2)
        new_src = adjust_rel_url(orig_src, depth_prefix)
        updated = attrs[:src_m.start(2)] + new_src + attrs[src_m.end(2):]

        local = resolve_local_asset(orig_src, base_dir=asset_base)
        if local and not re.search(r"\bwidth=", updated) and not re.search(r"\bheight=", updated):
            dims = image_dimensions(local)
            if dims:
                updated += f' width="{dims[0]}" height="{dims[1]}"'

        has_priority = re.search(r"\bfetchpriority=", updated) is not None
        has_loading = re.search(r"\bloading=", updated) is not None
        if has_priority and 'fetchpriority="high"' in updated:
            pass
        elif not has_loading:
            if lcp_budget[0] > 0:
                updated += ' fetchpriority="high"'
                lcp_budget[0] -= 1
            else:
                updated += ' loading="lazy" decoding="async"'
        elif not re.search(r"\bdecoding=", updated) and 'loading="lazy"' in updated:
            updated += ' decoding="async"'
        return f"<img{updated}>"

    return re.sub(r"<img\b([^>]*)>", repl, fragment)


def rewrite_relative_links(fragment: str, depth_prefix: str) -> str:
    if not depth_prefix:
        return fragment

    def repl(match: re.Match[str]) -> str:
        attr, quote, url = match.group(1), match.group(2), match.group(3)
        return f"{attr}={quote}{adjust_rel_url(url, depth_prefix)}{quote}"

    return re.sub(r'\b(href|src)=(["\'])([^"\']+)\2', repl, fragment)


def render_inline(text: str, depth_prefix: str = "") -> str:
    placeholders: list[str] = []

    def stash(html_str: str) -> str:
        idx = len(placeholders)
        placeholders.append(html_str)
        return f"\x00PH{idx}\x00"

    # Protect inline code first
    def code_repl(m: re.Match[str]) -> str:
        return stash(f"<code>{html.escape(m.group(1))}</code>")

    s = re.sub(r"`([^`]+)`", code_repl, text)

    # Protect inline raw HTML tags (e.g. <kbd>, <mark>, <a ...>, <span>, <time>)
    def tag_repl(m: re.Match[str]) -> str:
        return stash(m.group(0))

    s = re.sub(r"</?[a-zA-Z][a-zA-Z0-9-]*(?:\s+[^<>]*)?/?>", tag_repl, s)

    # Escape remaining text
    s = html.escape(s, quote=False)

    # Inline images ![alt](src "title")
    def img_repl(m: re.Match[str]) -> str:
        alt = m.group(1)
        src = adjust_rel_url(m.group(2).strip(), depth_prefix)
        title = m.group(3)
        title_attr = f' title="{html.escape(title)}"' if title else ""
        return stash(f'<img src="{html.escape(src)}" alt="{html.escape(alt)}"{title_attr}>')

    s = re.sub(r'!\[([^\]]*)\]\(([^)\s]+)(?:\s+"([^"]*)")?\)', img_repl, s)

    # Links [text](url)
    def link_repl(m: re.Match[str]) -> str:
        label = m.group(1)
        href = adjust_rel_url(m.group(2).strip(), depth_prefix)
        return stash(f'<a href="{html.escape(href)}">{label}</a>')

    s = re.sub(r"\[([^\]]+)\]\(([^)\s]+)\)", link_repl, s)

    # Bold and italic
    s = re.sub(r"\*\*([^*]+)\*\*", r"<strong>\1</strong>", s)
    s = re.sub(r"(?<!\*)\*([^*]+)\*(?!\*)", r"<em>\1</em>", s)

    # Restore placeholders
    for idx, content in enumerate(placeholders):
        s = s.replace(f"\x00PH{idx}\x00", content)
    return s


def render_markdown(md: str, depth_prefix: str = "") -> str:
    lines = md.replace("\r\n", "\n").split("\n")
    out: list[str] = []
    i = 0
    n = len(lines)
    used_ids: set[str] = set()

    def unique_id(text: str) -> str:
        base = slugify(text)
        cand = base
        k = 2
        while cand in used_ids:
            cand = f"{base}-{k}"
            k += 1
        used_ids.add(cand)
        return cand

    while i < n:
        line = lines[i]
        stripped = line.strip()

        if not stripped:
            i += 1
            continue

        # HTML comment block
        if stripped.startswith("<!--"):
            buf = [line]
            while "-->" not in lines[i] and i + 1 < n:
                i += 1
                buf.append(lines[i])
            out.append("\n".join(buf))
            i += 1
            continue

        # Raw HTML block passthrough
        tag_m = re.match(r"^<([a-zA-Z][a-zA-Z0-9-]*)\b", stripped)
        if tag_m and tag_m.group(1).lower() in BLOCK_HTML_TAGS:
            tag = tag_m.group(1).lower()
            buf = [line]
            if tag in VOID_HTML_TAGS:
                out.append(rewrite_relative_links("\n".join(buf), depth_prefix))
                i += 1
                continue
            open_pat = re.compile(rf"<{tag}\b[^>]*>", re.IGNORECASE)
            close_pat = re.compile(rf"</{tag}\s*>", re.IGNORECASE)
            depth = len(open_pat.findall(line)) - len(close_pat.findall(line))
            while depth > 0 and i + 1 < n:
                i += 1
                buf.append(lines[i])
                depth += len(open_pat.findall(lines[i])) - len(close_pat.findall(lines[i]))
            out.append(rewrite_relative_links("\n".join(buf), depth_prefix))
            i += 1
            continue

        # Fenced code block
        fence_m = re.match(r"^```([a-zA-Z0-9_-]*)\s*$", stripped)
        if fence_m:
            lang = fence_m.group(1)
            code_lines: list[str] = []
            i += 1
            while i < n and not lines[i].strip().startswith("```"):
                code_lines.append(lines[i])
                i += 1
            i += 1
            cls = f' class="language-{html.escape(lang)}"' if lang else ""
            out.append(
                f'<div class="terminal"><pre><code{cls}>{html.escape(chr(10).join(code_lines))}</code></pre></div>'
            )
            continue

        # Horizontal rule
        if re.match(r"^(?:---+|\*\*\*+|___+)\s*$", stripped):
            out.append('<hr class="upd-rule">')
            i += 1
            continue

        # Headings
        head_m = re.match(r"^(#{2,4})\s+(.+?)\s*$", stripped)
        if head_m:
            level = len(head_m.group(1))
            raw_title = head_m.group(2)
            hid = unique_id(raw_title)
            out.append(f'<h{level} id="{hid}">{render_inline(raw_title, depth_prefix)}</h{level}>')
            i += 1
            continue

        # Standalone Markdown image -> semantic <figure>
        fig_m = re.match(r'^!\[([^\]]*)\]\(([^)\s]+)(?:\s+"([^"]*)")?\)\s*$', stripped)
        if fig_m:
            alt, src, caption = fig_m.group(1), fig_m.group(2), fig_m.group(3)
            adj = adjust_rel_url(src, depth_prefix)
            cap_html = f"<figcaption>{render_inline(caption, depth_prefix)}</figcaption>" if caption else ""
            out.append(
                f'<figure class="upd-figure"><img src="{html.escape(adj)}" alt="{html.escape(alt)}">{cap_html}</figure>'
            )
            i += 1
            continue

        # Blockquote
        if stripped.startswith(">"):
            q_lines: list[str] = []
            while i < n and lines[i].strip().startswith(">"):
                q_lines.append(re.sub(r"^>\s?", "", lines[i].strip()))
                i += 1
            inner = render_inline(" ".join(q_lines), depth_prefix)
            out.append(f'<blockquote class="upd-quote"><p>{inner}</p></blockquote>')
            continue

        # Pipe table
        if (
            "|" in stripped
            and i + 1 < n
            and re.match(r"^\|?[\s:-]+\|[\s|:-]+$", lines[i + 1].strip())
        ):
            def split_row(row: str) -> list[str]:
                r = row.strip().strip("|")
                return [c.strip() for c in r.split("|")]

            headers = split_row(lines[i])
            i += 2
            rows: list[list[str]] = []
            while i < n and "|" in lines[i] and lines[i].strip():
                rows.append(split_row(lines[i]))
                i += 1
            th = "".join(f"<th>{render_inline(h, depth_prefix)}</th>" for h in headers)
            tb = "".join(
                "<tr>" + "".join(f"<td>{render_inline(c, depth_prefix)}</td>" for c in r) + "</tr>"
                for r in rows
            )
            out.append(f'<div class="table-wrap"><table><thead><tr>{th}</tr></thead><tbody>{tb}</tbody></table></div>')
            continue

        # Unordered list
        if re.match(r"^[-*]\s+", stripped):
            items: list[str] = []
            while i < n and re.match(r"^[-*]\s+", lines[i].strip()):
                item_lines = [re.sub(r"^[-*]\s+", "", lines[i].strip())]
                i += 1
                while i < n and lines[i].startswith("  ") and lines[i].strip() and not re.match(r"^[-*]\s+", lines[i].strip()):
                    item_lines.append(lines[i].strip())
                    i += 1
                items.append(f"<li>{render_inline(' '.join(item_lines), depth_prefix)}</li>")
            out.append("<ul>" + "".join(items) + "</ul>")
            continue

        # Ordered list
        if re.match(r"^\d+\.\s+", stripped):
            items = []
            while i < n and re.match(r"^\d+\.\s+", lines[i].strip()):
                item_lines = [re.sub(r"^\d+\.\s+", "", lines[i].strip())]
                i += 1
                while i < n and lines[i].startswith("  ") and lines[i].strip() and not re.match(r"^\d+\.\s+", lines[i].strip()):
                    item_lines.append(lines[i].strip())
                    i += 1
                items.append(f"<li>{render_inline(' '.join(item_lines), depth_prefix)}</li>")
            out.append("<ol>" + "".join(items) + "</ol>")
            continue

        # Paragraph
        p_lines = [stripped]
        i += 1
        while i < n:
            nxt = lines[i].strip()
            if (
                not nxt
                or nxt.startswith(("#", ">", "```", "<!--"))
                or re.match(r"^[-*]\s+", nxt)
                or re.match(r"^\d+\.\s+", nxt)
                or re.match(r"^(?:---+|\*\*\*+|___+)\s*$", nxt)
                or (re.match(r"^<([a-zA-Z][a-zA-Z0-9-]*)\b", nxt) and re.match(r"^<([a-zA-Z][a-zA-Z0-9-]*)\b", nxt).group(1).lower() in BLOCK_HTML_TAGS)
            ):
                break
            p_lines.append(nxt)
            i += 1
        out.append(f"<p>{render_inline(' '.join(p_lines), depth_prefix)}</p>")

    return "\n".join(out)


def extract_first_bento(rendered_html: str) -> str:
    m = re.search(r"<section\b[^>]*\bclass=[\"'][^\"']*\bbento\b[^\"']*[\"'][^>]*>", rendered_html)
    if not m:
        return ""
    start = m.start()
    open_pat = re.compile(r"<section\b[^>]*>", re.IGNORECASE)
    close_pat = re.compile(r"</section\s*>", re.IGNORECASE)
    pos = m.end()
    depth = 1
    for tok in re.finditer(r"</?section\b[^>]*>", rendered_html[pos:], re.IGNORECASE):
        if close_pat.match(tok.group(0)):
            depth -= 1
            if depth == 0:
                return rendered_html[start:pos + tok.end()]
        elif open_pat.match(tok.group(0)):
            depth += 1
    return ""


def format_date(iso: str) -> str:
    d = dt.date.fromisoformat(iso)
    return d.strftime("%d %b %Y").lstrip("0")


def nav_html(root_rel: str, current: str = "updates") -> str:
    def curr(name: str) -> str:
        return ' aria-current="page"' if current == name else ""

    return f"""  <header class="top">
    <div class="wrap top-row">
      <a class="brand" href="{root_rel}" aria-label="Playmat home">
        <img src="{root_rel}assets/brand/playmat-logo.svg" alt="Playmat" width="172" height="40">
      </a>
      <nav aria-label="Site">
        <ul class="nav">
          <li><a href="https://playmat.deimos.studio">Play online</a></li>
          <li><a href="{root_rel}#download">Download</a></li>
          <li><a href="{root_rel}#host">Run a server</a></li>
          <li><a href="{root_rel}updates/"{curr("updates")}>Updates</a></li>
          <li><a href="{root_rel}docs/"{curr("docs")}>Docs</a></li>
          <li><a href="{root_rel}rust/"{curr("rust")}>Rust port</a></li>
          <li><a href="{root_rel}benchmarks/"{curr("benchmarks")}>Benchmarks</a></li>
          <li><a href="https://github.com/arcanite24/playmat">GitHub</a></li>
        </ul>
      </nav>
    </div>
  </header>"""


def page_shell(
    *,
    title: str,
    description: str,
    url: str,
    og_image: str,
    root_rel: str,
    updates_rel: str,
    main_html: str,
    extra_script: str = "",
) -> str:
    script_tag = f'\n  <script src="{updates_rel}updates.js" defer></script>' if extra_script else ""
    return f"""<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>{html.escape(title)}</title>
  <meta name="description" content="{html.escape(description)}">
  <meta name="theme-color" content="#0b120f">
  <link rel="icon" href="{root_rel}assets/brand/playmat-mark.svg" type="image/svg+xml">
  <link rel="alternate" type="application/atom+xml" title="Playmat Updates" href="{updates_rel}feed.xml">
  <meta property="og:type" content="article">
  <meta property="og:title" content="{html.escape(title)}">
  <meta property="og:description" content="{html.escape(description)}">
  <meta property="og:url" content="{html.escape(url)}">
  <meta property="og:image" content="{html.escape(og_image)}">
  <meta name="twitter:card" content="summary_large_image">
  <link rel="preconnect" href="https://fonts.googleapis.com">
  <link rel="preconnect" href="https://fonts.gstatic.com" crossorigin>
  <link href="https://fonts.googleapis.com/css2?family=Barlow+Condensed:wght@600;700;800&family=Barlow:wght@400;500;600&display=swap" rel="stylesheet">
  <link rel="stylesheet" href="{root_rel}style.css">
  <link rel="stylesheet" href="{updates_rel}updates.css">{script_tag}
</head>
<body>
  <a class="skip" href="#main">Skip to content</a>

{nav_html(root_rel, current="updates")}

  <main id="main" class="upd-main">
{main_html}
  </main>

  <footer class="foot">
    <div class="wrap foot-row">
      <p><a href="{DISCORD_URL}" target="_blank" rel="noreferrer">Discord</a> · <a href="{updates_rel}feed.xml">Atom feed</a> · <a href="https://github.com/arcanite24/playmat/tree/master/site/updates/posts">Source Markdown</a> · <a href="https://github.com/arcanite24/playmat/releases">All releases</a></p>
      <p class="legal">Playmat is unofficial Fan Content permitted under the Fan Content Policy. Not approved/endorsed by Wizards. Portions of the materials used are property of Wizards of the Coast. &copy;Wizards of the Coast LLC.</p>
    </div>
  </footer>
</body>
</html>
"""


def build_post_page(post: Post, prev_post: Post | None, next_post: Post | None) -> str:
    version_chip = f'<span class="upd-chip upd-chip--version">{html.escape(post.version)}</span>' if post.version else ""
    pager_parts: list[str] = []
    if next_post:
        pager_parts.append(
            f'<a class="upd-pager-link" href="../{html.escape(next_post.slug)}/">'
            f'<span class="upd-pager-dir">Newer update</span>'
            f'<strong>{html.escape(next_post.title)}</strong></a>'
        )
    else:
        pager_parts.append("<span></span>")
    if prev_post:
        pager_parts.append(
            f'<a class="upd-pager-link upd-pager-link--next" href="../{html.escape(prev_post.slug)}/">'
            f'<span class="upd-pager-dir">Earlier update</span>'
            f'<strong>{html.escape(prev_post.title)}</strong></a>'
        )

    main_html = f"""    <div class="wrap">
      <nav class="upd-crumb" aria-label="Breadcrumb">
        <a href="../">&larr; All updates</a>
      </nav>

      <article class="upd-article">
        <header class="upd-article-head">
          <h1>{html.escape(post.title)}</h1>
          <div class="upd-meta">
            <time datetime="{html.escape(post.date)}">{html.escape(format_date(post.date))}</time>
            <span class="upd-chip">{html.escape(post.tag)}</span>
            {version_chip}
          </div>
          <p class="lede">{html.escape(post.summary)}</p>
        </header>

        <div class="upd-body">
{post.body_html}
        </div>
      </article>

      <nav class="upd-pager" aria-label="More updates">
        {"".join(pager_parts)}
      </nav>
    </div>"""

    if post.hero and not post.hero.startswith("http"):
        norm_rel = posixpath.normpath(f"updates/{post.hero}")
        og_img = f"{BASE_URL}/{norm_rel}"
    else:
        og_img = post.hero or f"{BASE_URL}/assets/og.png"
    return page_shell(
        title=f"{post.title} · Updates · Playmat",
        description=post.summary,
        url=f"{BASE_URL}/updates/{post.slug}/",
        og_image=og_img,
        root_rel="../../",
        updates_rel="../",
        main_html=main_html,
    )


def build_index_page(posts: list[Post]) -> str:
    tags: list[str] = []
    for p in posts:
        if p.tag and p.tag not in tags:
            tags.append(p.tag)

    featured_html = ""
    if posts:
        lead = posts[0]
        version_chip = f'<span class="upd-chip upd-chip--version">{html.escape(lead.version)}</span>' if lead.version else ""
        bento_block = lead.bento_preview_html
        featured_html = f"""    <section class="upd-featured" aria-labelledby="h-latest">
      <div class="wrap">
        <div class="upd-featured-head">
          <div class="upd-featured-title">
            <h2 id="h-latest"><a href="{html.escape(lead.slug)}/">{html.escape(lead.title)}</a></h2>
            <div class="upd-meta">
              <time datetime="{html.escape(lead.date)}">{html.escape(format_date(lead.date))}</time>
              <span class="upd-chip">{html.escape(lead.tag)}</span>
              {version_chip}
            </div>
          </div>
          <a class="btn" href="{html.escape(lead.slug)}/">Read full notes</a>
        </div>
        <p class="upd-featured-summary">{html.escape(lead.summary)}</p>
        {bento_block}
      </div>
    </section>"""

    filter_html = ""
    if len(tags) > 1:
        pills = ['<button type="button" class="upd-filter" data-tag="all" aria-pressed="true">All</button>']
        for t in tags:
            pills.append(
                f'<button type="button" class="upd-filter" data-tag="{html.escape(t)}" aria-pressed="false">{html.escape(t)}</button>'
            )
        filter_html = f'<div class="upd-filters" role="group" aria-label="Filter updates by category">{"".join(pills)}</div>'

    cards: list[str] = []
    for idx, p in enumerate(posts):
        version_chip = f'<span class="upd-chip upd-chip--version">{html.escape(p.version)}</span>' if p.version else ""
        img_html = ""
        if p.hero:
            dims = image_dimensions(resolve_local_asset(p.hero) or pathlib.Path())
            dim_attr = f' width="{dims[0]}" height="{dims[1]}"' if dims else ""
            fit_cls = " upd-card-img--contain" if p.hero_fit == "contain" else ""
            load_attr = ' loading="lazy" decoding="async"'
            img_html = (
                f'<img class="upd-card-img{fit_cls}" src="{html.escape(p.hero)}" '
                f'alt="{html.escape(p.hero_alt or p.title)}"{dim_attr}{load_attr}>'
            )
        cards.append(
            f"""          <article class="upd-card" data-tag="{html.escape(p.tag)}">
            {img_html}
            <header class="upd-card-head">
              <h3><a class="card-link" href="{html.escape(p.slug)}/">{html.escape(p.title)}</a></h3>
              <div class="upd-meta">
                <time datetime="{html.escape(p.date)}">{html.escape(format_date(p.date))}</time>
                <span class="upd-chip">{html.escape(p.tag)}</span>
                {version_chip}
              </div>
            </header>
            <p>{html.escape(p.summary)}</p>
            <footer>
              <span class="upd-card-cta" aria-hidden="true">Open update &rarr;</span>
            </footer>
          </article>"""
        )

    main_html = f"""    <section class="upd-hero">
      <div class="wrap upd-hero-row">
        <div class="upd-hero-copy">
          <h1>Updates &amp; announcements.</h1>
          <p class="lede">Release highlights, new modes, engine milestones, and visual updates for Playmat. Authored in Markdown and HTML right in the repository.</p>
        </div>
        <div class="upd-hero-actions">
          <a class="btn btn-discord" href="{DISCORD_URL}" target="_blank" rel="noreferrer">{DISCORD_SVG}<span>Join Discord</span></a>
          <a class="btn btn-quiet" href="feed.xml">Subscribe via Atom</a>
          <a class="btn btn-quiet" href="https://github.com/arcanite24/playmat/releases">GitHub releases</a>
        </div>
      </div>
    </section>

{featured_html}

    <section class="upd-archive" aria-labelledby="h-all">
      <div class="wrap">
        <div class="upd-archive-head">
          <h2 id="h-all">All updates</h2>
          {filter_html}
        </div>
        <div class="upd-grid">
{chr(10).join(cards)}
        </div>
      </div>
    </section>"""

    return page_shell(
        title="Updates · Playmat",
        description="Announcements, release highlights, and visual update logs for Playmat, a fan-made web client for XMage.",
        url=f"{BASE_URL}/updates/",
        og_image=f"{BASE_URL}/assets/og.png",
        root_rel="../",
        updates_rel="./",
        main_html=main_html,
        extra_script="updates.js",
    )


def build_atom_feed(posts: list[Post]) -> str:
    updated = f"{posts[0].date}T12:00:00Z" if posts else dt.datetime.now(dt.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
    entries: list[str] = []
    for p in posts:
        link = f"{BASE_URL}/updates/{p.slug}/"
        entries.append(
            f"""  <entry>
    <title>{html.escape(p.title)}</title>
    <link href="{html.escape(link)}"/>
    <id>{html.escape(link)}</id>
    <updated>{p.date}T12:00:00Z</updated>
    <category term="{html.escape(p.tag)}"/>
    <summary>{html.escape(p.summary)}</summary>
  </entry>"""
        )
    return f"""<?xml version="1.0" encoding="utf-8"?>
<feed xmlns="http://www.w3.org/2005/Atom">
  <title>Playmat Updates</title>
  <subtitle>Announcements, release highlights, and dev updates for Playmat.</subtitle>
  <link href="{BASE_URL}/updates/feed.xml" rel="self"/>
  <link href="{BASE_URL}/updates/"/>
  <id>{BASE_URL}/updates/</id>
  <updated>{updated}</updated>
  <author><name>Playmat</name></author>
{chr(10).join(entries)}
</feed>
"""


def rewrite_for_app(fragment: str, copied_assets: dict[pathlib.Path, str]) -> str:
    """Rewrites relative site URLs for the Play web app (/updates/images/ and public site docs)."""

    def map_image(src: str) -> str:
        if src.startswith(("http://", "https://", "data:", "/", "//")):
            return src
        local = resolve_local_asset(src, base_dir=UPDATES_DIR)
        if not local or not local.is_file():
            return src
        try:
            rel_img = local.relative_to(UPDATES_DIR / "images")
            web_path = f"/updates/images/{rel_img.as_posix()}"
        except ValueError:
            rel_site = local.relative_to(SITE_DIR)
            web_path = f"/updates/images/site/{rel_site.as_posix()}"
        copied_assets[local] = web_path.lstrip("/")
        return web_path

    def map_href(href: str) -> str:
        if href.startswith(("http://", "https://", "mailto:", "#", "/")):
            return href
        norm = posixpath.normpath(f"updates/{href}")
        return f"{BASE_URL}/{norm}"

    def attr_repl(m: re.Match[str]) -> str:
        attr, quote, val = m.group(1), m.group(2), m.group(3)
        if attr == "src":
            return f'{attr}={quote}{map_image(val)}{quote}'
        return f'{attr}={quote}{map_href(val)}{quote}'

    return re.sub(r'\b(href|src)=(["\'])([^"\']+)\2', attr_repl, fragment)


def load_posts(copied_assets: dict[pathlib.Path, str]) -> list[Post]:
    posts: list[Post] = []
    if not POSTS_DIR.is_dir():
        return posts
    for path in sorted(POSTS_DIR.glob("*.md")):
        meta, body_md = parse_frontmatter(path.read_text(encoding="utf-8"), path)
        title = meta.get("title")
        date = meta.get("date")
        if not title or not date:
            raise ValueError(f"{path}: frontmatter must include 'title' and 'date'")
        slug = meta.get("slug") or re.sub(r"^\d{4}-\d{2}-\d{2}-", "", path.stem)
        post = Post(
            slug=slug,
            title=title,
            date=date,
            tag=meta.get("tag", "Update"),
            version=meta.get("version", ""),
            summary=meta.get("summary", ""),
            hero=meta.get("hero", ""),
            hero_alt=meta.get("hero_alt", ""),
            hero_fit=meta.get("hero_fit", "cover"),
            source_path=path,
            body_md=body_md,
        )
        # Render full body for standalone page (one level deeper: ../ prefix)
        raw_post_html = render_markdown(body_md, depth_prefix="../")
        post.body_html = enhance_img_tags(raw_post_html, depth_prefix="", lcp_budget=[1], asset_base=UPDATES_DIR / slug)

        # Render bento preview for index page (same directory as images/)
        raw_index_html = render_markdown(body_md, depth_prefix="")
        bento_only = extract_first_bento(raw_index_html)
        post.bento_preview_html = enhance_img_tags(bento_only, depth_prefix="", lcp_budget=[1], asset_base=UPDATES_DIR) if bento_only else ""

        # Render app-ready HTML (absolute /updates/images/... paths and external docs links)
        app_full = enhance_img_tags(raw_index_html, depth_prefix="", lcp_budget=[1], asset_base=UPDATES_DIR)
        post.app_body_html = rewrite_for_app(app_full, copied_assets)
        post.app_bento_html = rewrite_for_app(post.bento_preview_html, copied_assets) if post.bento_preview_html else ""
        if post.hero:
            hero_tag = rewrite_for_app(f'<img src="{post.hero}">', copied_assets)
            hm = re.search(r'src="([^"]+)"', hero_tag)
            post.app_hero = hm.group(1) if hm else post.hero
        posts.append(post)

    posts.sort(key=lambda p: (p.date, p.slug), reverse=True)
    return posts


def write_app_bundle(posts: list[Post], copied_assets: dict[pathlib.Path, str]) -> None:
    if not (ROOT / "Mage.Web.Client" / "public").is_dir():
        return
    if APP_UPDATES_DIR.exists():
        shutil.rmtree(APP_UPDATES_DIR)
    APP_UPDATES_DIR.mkdir(parents=True, exist_ok=True)
    for src_path, rel_web in copied_assets.items():
        # rel_web starts with "updates/..."
        dest = ROOT / "Mage.Web.Client" / "public" / rel_web
        dest.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(src_path, dest)
    payload = [
        {
            "slug": p.slug,
            "title": p.title,
            "date": p.date,
            "dateLabel": format_date(p.date),
            "tag": p.tag,
            "version": p.version,
            "summary": p.summary,
            "hero": p.app_hero,
            "heroAlt": p.hero_alt or p.title,
            "heroFit": p.hero_fit,
            "bentoHtml": p.app_bento_html,
            "bodyHtml": p.app_body_html,
        }
        for p in posts
    ]
    (APP_UPDATES_DIR / "updates.json").write_text(json.dumps(payload, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")


def main() -> int:
    copied_assets: dict[pathlib.Path, str] = {}
    posts = load_posts(copied_assets)
    UPDATES_DIR.mkdir(parents=True, exist_ok=True)

    # Clean old generated post directories that no longer have a source post
    valid_slugs = {p.slug for p in posts}
    for child in UPDATES_DIR.iterdir():
        if child.is_dir() and child.name not in ("posts", "images") and child.name not in valid_slugs:
            for sub in child.rglob("*"):
                if sub.is_file():
                    sub.unlink()
            child.rmdir()

    for idx, post in enumerate(posts):
        next_post = posts[idx - 1] if idx > 0 else None
        prev_post = posts[idx + 1] if idx + 1 < len(posts) else None
        out_dir = UPDATES_DIR / post.slug
        out_dir.mkdir(parents=True, exist_ok=True)
        (out_dir / "index.html").write_text(build_post_page(post, prev_post, next_post), encoding="utf-8")

    (UPDATES_DIR / "index.html").write_text(build_index_page(posts), encoding="utf-8")
    (UPDATES_DIR / "feed.xml").write_text(build_atom_feed(posts), encoding="utf-8")
    write_app_bundle(posts, copied_assets)

    print(f"Built {len(posts)} update post(s) into {UPDATES_DIR.relative_to(ROOT)} and {APP_UPDATES_DIR.relative_to(ROOT)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
