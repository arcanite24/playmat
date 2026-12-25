#!/usr/bin/env python3
"""Validate and refresh Scryfall token and special-card image overrides.

The canonical override table lives at Mage.Web.Client/public/data/scryfall-links.json
(promoted from the retired Mage.Client WebClientImageLinksExportTest).

Usage:
    python3 rust/tools/scryfall_links.py validate [--file PATH] [--strict]
    python3 rust/tools/scryfall_links.py format [--file PATH]
    python3 rust/tools/scryfall_links.py set --section {cards,tokens} --key KEY --url URL [--file PATH]
    python3 rust/tools/scryfall_links.py remove --section {cards,tokens} --key KEY [--file PATH]
    python3 rust/tools/scryfall_links.py refresh --set SET_CODE [--file PATH] [--write] [--timeout SEC]
    python3 rust/tools/scryfall_links.py check-urls [--file PATH] [--section {cards,tokens}] [--set SET_CODE] [--limit N] [--timeout SEC]
"""
import argparse
import json
import pathlib
import re
import sys
import time
import urllib.error
import urllib.parse
import urllib.request

DEFAULT_FILE = (
    pathlib.Path(__file__).resolve().parents[2]
    / "Mage.Web.Client"
    / "public"
    / "data"
    / "scryfall-links.json"
)
SECTIONS = ("cards", "tokens")
SET_CODE_RE = re.compile(r"^[A-Z0-9]+$")
USER_AGENT = "Playmat-scryfall-links/1.0"
MIN_DELAY_SEC = 0.1


def canonical_bytes(data):
    return (
        json.dumps(data, ensure_ascii=False, sort_keys=True, separators=(",", ":"))
        + "\n"
    ).encode("utf-8")


def load_links(path):
    raw = path.read_bytes()
    data = json.loads(raw.decode("utf-8"))
    return data, raw


def write_links(path, data):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(canonical_bytes(data))


def validate_key(key):
    if not isinstance(key, str) or not key:
        return "key must be a non-empty string"
    if key != key.strip():
        return f"key has leading/trailing whitespace: {key!r}"
    parts = key.split("/")
    if len(parts) not in (2, 3):
        return f"key must be SET/Name or SET/Name/number: {key!r}"
    if any(not p for p in parts):
        return f"key has empty segment: {key!r}"
    if not SET_CODE_RE.fullmatch(parts[0]):
        return f"set code must be uppercase alphanumeric: {key!r}"
    return None


def validate_url(url):
    if not isinstance(url, str) or not url:
        return "url must be a non-empty string"
    if any(ch.isspace() for ch in url):
        return f"url contains whitespace: {url!r}"
    parsed = urllib.parse.urlparse(url)
    if parsed.scheme != "https" or not parsed.netloc:
        return f"url must be an https URL: {url!r}"
    if parsed.netloc == "api.scryfall.com" and not parsed.path.startswith("/cards/"):
        return f"Scryfall API url must target /cards/: {url!r}"
    return None


def validate_data(data, raw=None, strict=False):
    errors = []
    if not isinstance(data, dict):
        return ["top-level value must be a JSON object"]
    keys = set(data.keys())
    expected = set(SECTIONS)
    if keys != expected:
        errors.append(f"top-level keys must be {sorted(expected)}, got {sorted(keys)}")
        return errors

    for section in SECTIONS:
        table = data[section]
        if not isinstance(table, dict):
            errors.append(f"{section}: must be a JSON object")
            continue
        table_keys = list(table.keys())
        if table_keys != sorted(table_keys):
            errors.append(f"{section}: keys are not sorted")
        for key, url in table.items():
            key_err = validate_key(key)
            if key_err:
                errors.append(f"{section}: {key_err}")
            url_err = validate_url(url)
            if url_err:
                errors.append(f"{section}: {key}: {url_err}")

    if strict and raw is not None and raw != canonical_bytes(data):
        errors.append("file is not in canonical compact sorted JSON format (run 'format')")

    return errors


def scryfall_get_json(url, timeout):
    req = urllib.request.Request(url, headers={"User-Agent": USER_AGENT, "Accept": "application/json"})
    for attempt in range(3):
        try:
            with urllib.request.urlopen(req, timeout=timeout) as resp:
                return json.loads(resp.read().decode("utf-8"))
        except urllib.error.HTTPError as err:
            if err.code == 429 and attempt < 2:
                retry = float(err.headers.get("Retry-After", "1"))
                time.sleep(max(retry, 1.0))
                continue
            raise
    raise RuntimeError(f"failed to fetch {url}")


def scryfall_head_status(url, timeout):
    req = urllib.request.Request(url, method="HEAD", headers={"User-Agent": USER_AGENT})
    try:
        with urllib.request.urlopen(req, timeout=timeout) as resp:
            return resp.status
    except urllib.error.HTTPError as err:
        return err.code


def cmd_validate(args):
    data, raw = load_links(args.file)
    errors = validate_data(data, raw=raw, strict=args.strict)
    if errors:
        for err in errors[:50]:
            print(f"error: {err}", file=sys.stderr)
        if len(errors) > 50:
            print(f"error: ... and {len(errors) - 50} more", file=sys.stderr)
        return 1
    print(f"ok: {args.file} (cards={len(data['cards'])}, tokens={len(data['tokens'])})")
    return 0


def cmd_format(args):
    data, _ = load_links(args.file)
    errors = validate_data(data)
    non_order_errors = [e for e in errors if not e.endswith("keys are not sorted")]
    if non_order_errors:
        for err in non_order_errors[:50]:
            print(f"error: {err}", file=sys.stderr)
        return 1
    write_links(args.file, data)
    print(f"formatted: {args.file} (cards={len(data['cards'])}, tokens={len(data['tokens'])})")
    return 0


def cmd_set(args):
    key_err = validate_key(args.key)
    if key_err:
        print(f"error: {key_err}", file=sys.stderr)
        return 1
    url_err = validate_url(args.url)
    if url_err:
        print(f"error: {url_err}", file=sys.stderr)
        return 1
    data, _ = load_links(args.file)
    prev = data[args.section].get(args.key)
    data[args.section][args.key] = args.url
    write_links(args.file, data)
    action = "updated" if prev is not None else "added"
    print(f"{action}: [{args.section}] {args.key} -> {args.url}")
    return 0


def cmd_remove(args):
    data, _ = load_links(args.file)
    if args.key not in data[args.section]:
        print(f"error: key not found in {args.section}: {args.key}", file=sys.stderr)
        return 1
    del data[args.section][args.key]
    write_links(args.file, data)
    print(f"removed: [{args.section}] {args.key}")
    return 0


def fetch_set_tokens(set_code, timeout):
    token_set = f"t{set_code.lower()}"
    query = urllib.parse.urlencode({"q": f"e:{token_set} is:token", "order": "set", "unique": "prints"})
    url = f"https://api.scryfall.com/cards/search?{query}"
    cards = []
    while url:
        time.sleep(MIN_DELAY_SEC)
        try:
            page = scryfall_get_json(url, timeout)
        except urllib.error.HTTPError as err:
            if err.code == 404:
                return []
            raise
        cards.extend(page.get("data", []))
        url = page.get("next_page") if page.get("has_more") else None
    return cards


def build_token_entries(set_code, cards):
    by_name = {}
    for card in cards:
        name = card.get("name", "").strip()
        number = str(card.get("collector_number", "")).strip()
        if not name or not number:
            continue
        by_name.setdefault(name, []).append((number, card))

    entries = {}
    token_set = f"t{set_code.lower()}"
    for name, items in sorted(by_name.items()):
        if len(items) == 1:
            number, _ = items[0]
            entries[f"{set_code}/{name}"] = f"https://api.scryfall.com/cards/{token_set}/{number}/en?format=image"
        else:
            for idx, (number, _) in enumerate(items, start=1):
                entries[f"{set_code}/{name}/{idx}"] = f"https://api.scryfall.com/cards/{token_set}/{number}/en?format=image"
    return entries


def cmd_refresh(args):
    set_code = args.set.upper()
    if not SET_CODE_RE.fullmatch(set_code):
        print(f"error: invalid set code: {args.set!r}", file=sys.stderr)
        return 1
    data, _ = load_links(args.file)
    cards = fetch_set_tokens(set_code, args.timeout)
    if not cards:
        print(f"no Scryfall tokens found for set {set_code} (t{set_code.lower()})")
        return 0
    discovered = build_token_entries(set_code, cards)
    added = {}
    for key, url in discovered.items():
        if key not in data["tokens"]:
            added[key] = url
    print(f"{set_code}: discovered {len(discovered)} token entries, {len(added)} new")
    for key, url in sorted(added.items()):
        print(f"  + {key} -> {url}")
    if args.write and added:
        data["tokens"].update(added)
        write_links(args.file, data)
        print(f"wrote {len(added)} new token entries to {args.file}")
    elif added:
        print("dry run: re-run with --write to save changes")
    return 0


def cmd_check_urls(args):
    data, _ = load_links(args.file)
    sections = (args.section,) if args.section else SECTIONS
    set_filter = args.set.upper() if args.set else None
    checked = 0
    failures = []

    for section in sections:
        for key, url in data[section].items():
            if set_filter and not key.startswith(f"{set_filter}/"):
                continue
            if args.limit is not None and checked >= args.limit:
                break
            time.sleep(MIN_DELAY_SEC)
            status = scryfall_head_status(url, args.timeout)
            checked += 1
            if status not in (200, 301, 302, 303, 307, 308):
                failures.append((section, key, status, url))
                print(f"fail [{status}] {section}: {key} -> {url}", file=sys.stderr)
        if args.limit is not None and checked >= args.limit:
            break

    print(f"checked {checked} URL(s), {len(failures)} failure(s)")
    return 1 if failures else 0


def build_parser():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = parser.add_subparsers(dest="command", required=True)

    p_val = sub.add_parser("validate", help="Validate schema, key format, URLs, and ordering")
    p_val.add_argument("--file", type=pathlib.Path, default=DEFAULT_FILE)
    p_val.add_argument("--strict", action="store_true", help="Also verify exact canonical JSON bytes")
    p_val.set_defaults(func=cmd_validate)

    p_fmt = sub.add_parser("format", help="Write canonical compact sorted JSON in place")
    p_fmt.add_argument("--file", type=pathlib.Path, default=DEFAULT_FILE)
    p_fmt.set_defaults(func=cmd_format)

    p_set = sub.add_parser("set", help="Add or update a single override entry")
    p_set.add_argument("--file", type=pathlib.Path, default=DEFAULT_FILE)
    p_set.add_argument("--section", choices=SECTIONS, required=True)
    p_set.add_argument("--key", required=True)
    p_set.add_argument("--url", required=True)
    p_set.set_defaults(func=cmd_set)

    p_rm = sub.add_parser("remove", help="Remove a single override entry")
    p_rm.add_argument("--file", type=pathlib.Path, default=DEFAULT_FILE)
    p_rm.add_argument("--section", choices=SECTIONS, required=True)
    p_rm.add_argument("--key", required=True)
    p_rm.set_defaults(func=cmd_remove)

    p_ref = sub.add_parser("refresh", help="Discover token overrides for a set from Scryfall")
    p_ref.add_argument("--file", type=pathlib.Path, default=DEFAULT_FILE)
    p_ref.add_argument("--set", required=True, help="XMage/Scryfall set code (e.g. ECL)")
    p_ref.add_argument("--write", action="store_true", help="Persist newly discovered entries")
    p_ref.add_argument("--timeout", type=float, default=15.0)
    p_ref.set_defaults(func=cmd_refresh)

    p_chk = sub.add_parser("check-urls", help="Verify override URLs respond via HTTP HEAD")
    p_chk.add_argument("--file", type=pathlib.Path, default=DEFAULT_FILE)
    p_chk.add_argument("--section", choices=SECTIONS)
    p_chk.add_argument("--set", help="Filter entries to a single set code")
    p_chk.add_argument("--limit", type=int, help="Maximum number of URLs to check")
    p_chk.add_argument("--timeout", type=float, default=15.0)
    p_chk.set_defaults(func=cmd_check_urls)

    return parser


def main(argv=None):
    parser = build_parser()
    args = parser.parse_args(argv)
    return args.func(args)


if __name__ == "__main__":
    sys.exit(main())
