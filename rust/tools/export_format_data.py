#!/usr/bin/env python3
"""Exports declarative format, bracket, booster-set, and draft-cube data from Java sources into data/.

Seeds:
  - data/formats/base.toml       (Constructed base ban list)
  - data/formats/brackets.toml   (CommanderBrackets game changers, fast mana, infinite combos)
  - data/formats/<slug>.toml     (one TOML file per deckType registered in Mage.Server/config/config.xml)
  - data/boosters/<type>.toml    (all ExpansionSet definitions grouped by SetType)
  - data/cubes/<slug>.json       (one JSON file per active draftCube in Mage.Server/config/config.xml)

Run from the repository root:
    python3 rust/tools/export_format_data.py
"""

import ast
import datetime
import glob
import json
import os
import re
import xml.etree.ElementTree as ET

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
CONFIG_XML = os.path.join(ROOT, "Mage.Server", "config", "config.xml")
CONSTRUCTED_JAVA = os.path.join(ROOT, "Mage", "src", "main", "java", "mage", "cards", "decks", "Constructed.java")
BRACKETS_JAVA = os.path.join(ROOT, "Mage", "src", "main", "java", "mage", "cards", "decks", "CommanderBrackets.java")
COMBOS_TXT = os.path.join(ROOT, "Mage", "src", "main", "resources", "brackets", "infinite-combos.txt")
SETS_DIR = os.path.join(ROOT, "Mage.Sets", "src", "mage", "sets")
DECK_CONSTRUCTED_DIR = os.path.join(ROOT, "Mage.Server.Plugins", "Mage.Deck.Constructed", "src", "mage", "deck")
DECK_LIMITED_DIR = os.path.join(ROOT, "Mage.Server.Plugins", "Mage.Deck.Limited", "src", "mage", "deck")
CUBES_DIR = os.path.join(
    ROOT, "Mage.Server.Plugins", "Mage.Tournament.BoosterDraft", "src", "mage", "tournament", "cubes"
)

DATA_FORMATS = os.path.join(ROOT, "data", "formats")
DATA_BOOSTERS = os.path.join(ROOT, "data", "boosters")
DATA_CUBES = os.path.join(ROOT, "data", "cubes")

MONTH_NAMES = [
    "",
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
]

JAVA_CALENDAR_MONTHS = {
    "JANUARY": 1,
    "FEBRUARY": 2,
    "MARCH": 3,
    "APRIL": 4,
    "MAY": 5,
    "JUNE": 6,
    "JULY": 7,
    "AUGUST": 8,
    "SEPTEMBER": 9,
    "OCTOBER": 10,
    "NOVEMBER": 11,
    "DECEMBER": 12,
}

PLAIN_OVERRIDE_METHODS = {
    "validate",
    "getDeckMinSize",
    "getSideboardMinSize",
    "getEdhPowerLevel",
    "legalRarity",
    "isSetAllowed",
    "legalSets",
    "checkCounts",
    "countCards",
}


def strip_java_comments(src: str) -> str:
    """Strips // and /* */ comments while preserving string literals."""
    out = []
    i = 0
    n = len(src)
    while i < n:
        ch = src[i]
        if ch == '"':
            j = i + 1
            while j < n:
                if src[j] == "\\" and j + 1 < n:
                    j += 2
                    continue
                if src[j] == '"':
                    j += 1
                    break
                j += 1
            out.append(src[i:j])
            i = j
        elif ch == "/" and i + 1 < n and src[i + 1] == "/":
            j = src.find("\n", i)
            if j == -1:
                break
            out.append("\n")
            i = j + 1
        elif ch == "/" and i + 1 < n and src[i + 1] == "*":
            j = src.find("*/", i + 2)
            if j == -1:
                break
            out.append(" ")
            i = j + 2
        else:
            out.append(ch)
            i += 1
    return "".join(out)


def unescape_java_string(raw: str) -> str:
    return (
        raw.replace('\\"', '"')
        .replace("\\'", "'")
        .replace("\\n", "\n")
        .replace("\\t", "\t")
        .replace("\\\\", "\\")
    )


def toml_escape(val: str) -> str:
    escaped = (
        val.replace("\\", "\\\\")
        .replace('"', '\\"')
        .replace("\n", "\\n")
        .replace("\r", "\\r")
        .replace("\t", "\\t")
    )
    return f'"{escaped}"'


def format_toml_array(key: str, items: list[str]) -> list[str]:
    if not items:
        return [f"{key} = []"]
    lines = [f"{key} = ["]
    for item in items:
        lines.append(f"  {toml_escape(item)},")
    lines.append("]")
    return lines


def slugify(text: str) -> str:
    slug = re.sub(r"[^a-z0-9]+", "-", text.lower()).strip("-")
    return slug or "item"


def safe_eval_number(expr: str) -> float:
    cleaned = expr.strip()
    if cleaned == "Integer.MAX_VALUE":
        return 0.0
    node = ast.parse(cleaned, mode="eval")

    def _eval(n):
        if isinstance(n, ast.Expression):
            return _eval(n.body)
        if isinstance(n, ast.Constant) and isinstance(n.value, (int, float)):
            return float(n.value)
        if isinstance(n, ast.UnaryOp) and isinstance(n.op, (ast.UAdd, ast.USub)):
            v = _eval(n.operand)
            return v if isinstance(n.op, ast.UAdd) else -v
        if isinstance(n, ast.BinOp) and isinstance(n.op, (ast.Add, ast.Sub, ast.Mult, ast.Div)):
            l, r = _eval(n.left), _eval(n.right)
            if isinstance(n.op, ast.Add):
                return l + r
            if isinstance(n.op, ast.Sub):
                return l - r
            if isinstance(n.op, ast.Mult):
                return l * r
            return l / r
        raise ValueError(f"Unsupported numeric expression: {expr!r}")

    return _eval(node)


def is_standard_legal(set_type: str) -> bool:
    return set_type in ("CORE", "EXPANSION", "SUPPLEMENTAL_STANDARD_LEGAL")


def is_modern_legal(set_type: str) -> bool:
    return is_standard_legal(set_type) or set_type == "SUPPLEMENTAL_MODERN_LEGAL"


def is_historic_legal(set_type: str) -> bool:
    return is_standard_legal(set_type) or set_type == "MAGIC_ARENA"


def is_eternal_legal(set_type: str) -> bool:
    return set_type not in ("CUSTOM_SET", "JOKE_SET", "REMIX", "MAGIC_ARENA")


def parse_expansion_sets() -> tuple[list[dict], dict[str, str]]:
    """Parses all Mage.Sets/src/mage/sets/*.java files. Returns (sets_list, class_name_to_code)."""
    sets_list = []
    class_to_code = {}
    for path in sorted(glob.glob(os.path.join(SETS_DIR, "*.java"))):
        cls_name = os.path.splitext(os.path.basename(path))[0]
        raw = open(path, encoding="utf-8").read()
        src = strip_java_comments(raw)
        m = re.search(
            r'super\(\s*"((?:[^"\\]|\\.)*)"\s*,\s*"([^"]+)"\s*,\s*(?:ExpansionSet\.)?buildDate\(\s*(\d+)\s*,\s*(\d+)\s*,\s*(\d+)\s*\)\s*,\s*SetType\.(\w+)\s*\)',
            src,
            re.S,
        )
        if not m:
            raise RuntimeError(f"Could not parse ExpansionSet super() in {path}")
        name = unescape_java_string(m.group(1))
        code = m.group(2)
        year, month, day = int(m.group(3)), int(m.group(4)), int(m.group(5))
        set_type = m.group(6)
        release_date = f"{year:04d}-{month:02d}-{day:02d}"

        entry = {
            "code": code,
            "name": name,
            "release_date": release_date,
            "set_type": set_type,
            "block_name": "",
            "rotation_set": False,
            "has_boosters": False,
            "has_basic_lands": True,
            "num_common": 0,
            "num_uncommon": 0,
            "num_rare": 0,
            "num_land": 0,
            "ratio_mythic": 0.0,
            "max_card_number_in_booster": 0,
        }

        # Apply constructor statements before cards.add(...) in source order
        ctor_end = src.find("cards.add(")
        ctor_body = src[:ctor_end] if ctor_end != -1 else src
        for stmt in ctor_body.split(";"):
            s = stmt.strip()
            if not s:
                continue

            # Helper calls
            hm = re.search(r"this\.enableDraftBooster\(([^)]+)\)", s)
            if hm:
                args = [int(safe_eval_number(a)) for a in hm.group(1).split(",")]
                entry["has_boosters"] = True
                entry["max_card_number_in_booster"] = args[0]
                entry["num_land"] = args[1]
                entry["has_basic_lands"] = args[1] > 0
                entry["num_common"] = args[2]
                entry["num_uncommon"] = args[3]
                entry["num_rare"] = args[4]
                entry["ratio_mythic"] = 8.0
                continue

            hm = re.search(r"this\.enableSetBooster\(([^)]+)\)", s)
            if hm:
                entry["has_boosters"] = True
                entry["max_card_number_in_booster"] = int(safe_eval_number(hm.group(1)))
                entry["has_basic_lands"] = True
                entry["num_land"] = 1
                entry["num_common"] = 6
                entry["num_uncommon"] = 3
                entry["num_rare"] = 2
                entry["ratio_mythic"] = 8.0
                continue

            hm = re.search(r"this\.(?:enablePlayBooster|enableArenaBooster)\(([^)]+)\)", s)
            if hm:
                entry["has_boosters"] = True
                entry["max_card_number_in_booster"] = int(safe_eval_number(hm.group(1)))
                entry["has_basic_lands"] = True
                entry["num_land"] = 1
                entry["num_common"] = 7
                entry["num_uncommon"] = 4
                entry["num_rare"] = 2
                entry["ratio_mythic"] = 8.0
                continue

            hm = re.search(r"this\.enableCollectorBooster\(([^)]+)\)", s)
            if hm:
                args = [int(safe_eval_number(a)) for a in hm.group(1).split(",")]
                entry["has_boosters"] = True
                entry["max_card_number_in_booster"] = args[0]
                if len(args) == 1:
                    land, common, uncommon, rare = 1, 5, 4, 5
                else:
                    land, common, uncommon, rare = args[1], args[2], args[3], args[4]
                entry["num_land"] = land
                entry["has_basic_lands"] = land > 0
                entry["num_common"] = common
                entry["num_uncommon"] = uncommon
                entry["num_rare"] = rare
                entry["ratio_mythic"] = 8.0
                continue

            # Direct field assignments
            fm = re.search(r'(?:this\.)?blockName\s*=\s*"((?:[^"\\]|\\.)*)"', s)
            if fm:
                entry["block_name"] = unescape_java_string(fm.group(1))
                continue

            fm = re.search(r"(?:this\.)?rotationSet\s*=\s*(true|false)", s)
            if fm:
                entry["rotation_set"] = fm.group(1) == "true"
                continue

            fm = re.search(r"(?:this\.)?hasBoosters\s*=\s*(true|false)", s)
            if fm:
                entry["has_boosters"] = fm.group(1) == "true"
                continue

            fm = re.search(r"(?:this\.)?hasBasicLands\s*=\s*(true|false)", s)
            if fm:
                entry["has_basic_lands"] = fm.group(1) == "true"
                continue

            for java_field, key in [
                ("numBoosterCommon", "num_common"),
                ("numBoosterUncommon", "num_uncommon"),
                ("numBoosterRare", "num_rare"),
                ("numBoosterLands", "num_land"),
                ("maxCardNumberInBooster", "max_card_number_in_booster"),
            ]:
                fm = re.search(rf"(?:this\.)?{java_field}\s*=\s*(.+)$", s)
                if fm:
                    entry[key] = int(safe_eval_number(fm.group(1)))
                    break
            else:
                fm = re.search(r"(?:this\.)?ratioBoosterMythic\s*=\s*(.+)$", s)
                if fm:
                    entry["ratio_mythic"] = round(safe_eval_number(fm.group(1)), 6)

        sets_list.append(entry)
        class_to_code[cls_name] = code

    sets_list.sort(key=lambda x: x["code"])
    return sets_list, class_to_code


def write_boosters(sets_list: list[dict]) -> int:
    os.makedirs(DATA_BOOSTERS, exist_ok=True)
    for old in glob.glob(os.path.join(DATA_BOOSTERS, "*.toml")):
        os.remove(old)

    by_type: dict[str, list[dict]] = {}
    for s in sets_list:
        by_type.setdefault(s["set_type"], []).append(s)

    files_written = 0
    for set_type, items in sorted(by_type.items()):
        slug = set_type.lower()
        out_path = os.path.join(DATA_BOOSTERS, f"{slug}.toml")
        lines = [
            f"# Expansion sets of type {set_type} (generated by rust/tools/export_format_data.py)",
            "",
        ]
        for s in sorted(items, key=lambda x: x["code"]):
            lines.append("[[sets]]")
            lines.append(f"code = {toml_escape(s['code'])}")
            lines.append(f"name = {toml_escape(s['name'])}")
            lines.append(f"release_date = {toml_escape(s['release_date'])}")
            lines.append(f"set_type = {toml_escape(s['set_type'])}")
            if s["block_name"]:
                lines.append(f"block_name = {toml_escape(s['block_name'])}")
            if s["rotation_set"]:
                lines.append("rotation_set = true")
            lines.append(f"has_boosters = {'true' if s['has_boosters'] else 'false'}")
            lines.append(f"has_basic_lands = {'true' if s['has_basic_lands'] else 'false'}")
            lines.append(f"num_common = {s['num_common']}")
            lines.append(f"num_uncommon = {s['num_uncommon']}")
            lines.append(f"num_rare = {s['num_rare']}")
            lines.append(f"num_land = {s['num_land']}")
            lines.append(f"ratio_mythic = {s['ratio_mythic']:.6f}".rstrip("0").rstrip(".") if "." in f"{s['ratio_mythic']:.6f}" else f"ratio_mythic = {s['ratio_mythic']}.0")
            # Ensure valid TOML float (must have decimal point)
            if "." not in lines[-1].split("=", 1)[1]:
                lines[-1] += ".0"
            if s["max_card_number_in_booster"]:
                lines.append(f"max_card_number_in_booster = {s['max_card_number_in_booster']}")
            lines.append("")
        with open(out_path, "w", encoding="utf-8") as f:
            f.write("\n".join(lines))
        files_written += 1
    return files_written


def parse_constructed_base_bans() -> list[str]:
    src = strip_java_comments(open(CONSTRUCTED_JAVA, encoding="utf-8").read())
    return [unescape_java_string(m.group(1)) for m in re.finditer(r'banned\.add\("((?:[^"\\]|\\.)*)"\)', src)]


def parse_brackets() -> dict:
    src = strip_java_comments(open(BRACKETS_JAVA, encoding="utf-8").read())

    def extract_set(const_name: str) -> list[str]:
        m = re.search(rf"{const_name}\s*=\s*new\s+HashSet<>\(Arrays\.asList\((.*?)\)\);", src, re.S)
        if not m:
            raise RuntimeError(f"Could not find {const_name} in CommanderBrackets.java")
        items = [unescape_java_string(x.group(1)) for x in re.finditer(r'"((?:[^"\\]|\\.)*)"', m.group(1))]
        return sorted(set(items))

    combos = set()
    with open(COMBOS_TXT, encoding="utf-8") as f:
        for line in f:
            line = line.strip()
            if not line or line.startswith("#"):
                continue
            parts = line.split("@")
            if len(parts) != 2:
                continue
            parts.sort()
            combos.add("@".join(parts))

    return {
        "game_changers": extract_set("GAME_CHANGERS"),
        "fast_mana_game_changers": extract_set("FAST_MANA_GAME_CHANGERS"),
        "combos": sorted(combos),
    }


def resolve_standard_sets(sets_list: list[dict], today: datetime.date) -> list[str]:
    rot = [
        s
        for s in sets_list
        if s["rotation_set"] and datetime.date.fromisoformat(s["release_date"]) <= today
    ]
    rot.sort(key=lambda s: s["release_date"], reverse=True)
    earliest = rot[2]["release_date"] if len(rot) > 2 else "1993-01-01"
    return [
        s["code"]
        for s in sets_list
        if is_standard_legal(s["set_type"]) and s["release_date"] >= earliest
    ]


def resolve_extended_sets(sets_list: list[dict], today: datetime.date) -> list[str]:
    # Java Calendar.MONTH is 0-indexed: month > 9 means November or December (1-indexed > 10)
    cutoff_year = today.year - 3 if (today.month - 1) > 9 else today.year - 4
    cutoff = f"{cutoff_year:04d}-09-01"
    return [
        s["code"]
        for s in sets_list
        if is_standard_legal(s["set_type"]) and s["release_date"] > cutoff
    ]


def find_deck_class_file(cls_name: str) -> str:
    for d in (DECK_CONSTRUCTED_DIR, DECK_LIMITED_DIR):
        p = os.path.join(d, f"{cls_name}.java")
        if os.path.exists(p):
            return p
    raise FileNotFoundError(f"Deck validator class not found: {cls_name}")


def load_deck_class_hierarchy() -> dict[str, dict]:
    """Loads metadata for every Java deck validator class."""
    info = {}
    for d in (DECK_CONSTRUCTED_DIR, DECK_LIMITED_DIR):
        for p in sorted(glob.glob(os.path.join(d, "*.java"))):
            cls = os.path.splitext(os.path.basename(p))[0]
            src = strip_java_comments(open(p, encoding="utf-8").read())
            ext_m = re.search(r"class\s+" + re.escape(cls) + r"\s+extends\s+(\w+)", src)
            parent = ext_m.group(1) if ext_m else None
            overrides = set(re.findall(r"@Override\s+(?:public|protected)\s+\S+\s+(\w+)\s*\(", src))
            info[cls] = {"path": p, "src": src, "parent": parent, "overrides": overrides}
    return info


def is_constructed_subclass(cls: str, classes: dict[str, dict]) -> bool:
    cur = cls
    while cur:
        if cur == "Constructed":
            return True
        if cur == "DeckValidator":
            return False
        cur = classes.get(cur, {}).get("parent")
    return False


def is_plain_constructed(cls: str, classes: dict[str, dict]) -> bool:
    if not is_constructed_subclass(cls, classes):
        return False
    cur = cls
    while cur and cur not in ("Constructed", "DeckValidator"):
        c = classes.get(cur)
        if not c:
            break
        if c["overrides"] & PLAIN_OVERRIDE_METHODS:
            return False
        cur = c["parent"]
    return True


def resolve_int_getter(cls: str, method: str, classes: dict[str, dict], default: int) -> int:
    cur = cls
    while cur and cur not in ("Constructed", "DeckValidator"):
        src = classes[cur]["src"]
        m = re.search(rf"public\s+int\s+{method}\s*\(\s*\)\s*\{{(.*?)\}}", src, re.S)
        if m:
            rm = re.search(r"return\s+([^;]+);", m.group(1))
            if rm:
                return int(safe_eval_number(rm.group(1)))
        cur = classes[cur]["parent"]
    return default


def parse_title_and_short_name(cls: str, config_name: str, classes: dict[str, dict]) -> tuple[str, str]:
    src = classes[cls]["src"]
    # Find zero-arg constructor body
    cm = re.search(rf"public\s+{re.escape(cls)}\s*\(\s*\)\s*\{{", src)
    if not cm:
        title = config_name
        short_name = title.split("-", 1)[1].strip() if "-" in title else title
        return title, short_name

    snippet = src[cm.end() : cm.end() + 400]
    m2 = re.search(r'(?:super|this)\(\s*"((?:[^"\\]|\\.)*)"\s*,\s*(null|"((?:[^"\\]|\\.)*)")\s*\)', snippet)
    if m2:
        title = unescape_java_string(m2.group(1))
        if m2.group(2) == "null":
            short_name = title.split("-", 1)[1].strip() if "-" in title else title
        else:
            short_name = unescape_java_string(m2.group(3))
        return title, short_name

    m1 = re.search(r'(?:super|this)\(\s*"((?:[^"\\]|\\.)*)"\s*\)', snippet)
    if m1:
        title = unescape_java_string(m1.group(1))
        short_name = title.split("-", 1)[1].strip() if "-" in title else title
        return title, short_name

    title = config_name
    short_name = title.split("-", 1)[1].strip() if "-" in title else title
    return title, short_name


def extract_list_adds(src: str, field_name: str) -> list[str]:
    return [
        unescape_java_string(m.group(1))
        for m in re.finditer(rf'\b{re.escape(field_name)}\.add\(\s*"((?:[^"\\]|\\.)*)"\s*\)', src)
    ]


def parse_format(
    config_name: str,
    fqcn: str,
    order: int,
    classes: dict[str, dict],
    sets_list: list[dict],
    class_to_code: dict[str, str],
    today: datetime.date,
) -> dict:
    cls = fqcn.split(".")[-1]
    c = classes[cls]
    src = c["src"]
    is_constructed = is_constructed_subclass(cls, classes)
    plain = is_plain_constructed(cls, classes)

    title, short_name = parse_title_and_short_name(cls, config_name, classes)
    default_deck_min = 60 if is_constructed else 40
    deck_min = resolve_int_getter(cls, "getDeckMinSize", classes, default_deck_min)
    sideboard_min = resolve_int_getter(cls, "getSideboardMinSize", classes, 0)

    include_base_bans = is_constructed and ("banned.clear()" not in src)

    # Determine set rule and set codes
    set_rule = "none"
    set_since = ""
    extra_sets: list[str] = []
    set_codes: list[str] = []

    if is_constructed:
        # HistoricalType2 and SuperType2 populate setCodes/banned dynamically inside validate(), not constructor
        if cls in ("HistoricalType2", "SuperType2"):
            set_rule = "none"
            set_codes = []
        # Check chain for set rules (e.g., DuelCommander extends Commander which adds eternal sets)
        elif "Standard.makeLegalSets()" in src or "makeLegalSets()" in src:
            set_rule = "standard_rotation"
            set_codes = resolve_standard_sets(sets_list, today)
        elif cls == "Extended":
            set_rule = "extended"
            set_codes = resolve_extended_sets(sets_list, today)
        elif re.search(r"new\s+GregorianCalendar\(\s*(\d+)\s*,\s*Calendar\.(\w+)\s*,\s*(\d+)\s*\)", src):
            dm = re.search(r"new\s+GregorianCalendar\(\s*(\d+)\s*,\s*Calendar\.(\w+)\s*,\s*(\d+)\s*\)", src)
            y, m, d = int(dm.group(1)), JAVA_CALENDAR_MONTHS[dm.group(2)], int(dm.group(3))
            set_since = f"{y:04d}-{m:02d}-{d:02d}"
            if "isModernLegal()" in src:
                set_rule = "modern_since"
                set_codes = [s["code"] for s in sets_list if is_modern_legal(s["set_type"]) and s["release_date"] >= set_since]
            elif "isHistoricLegal()" in src:
                set_rule = "historic_since"
                set_codes = [s["code"] for s in sets_list if is_historic_legal(s["set_type"]) and s["release_date"] >= set_since]
            else:
                set_rule = "standard_since"
                set_codes = [s["code"] for s in sets_list if is_standard_legal(s["set_type"]) and s["release_date"] >= set_since]
            extra_sets = [m.group(1) for m in re.finditer(r'setCodes\.add\(\s*"([^"]+)"\s*\)', src)]
            for code in extra_sets:
                if code not in set_codes:
                    set_codes.append(code)
        elif "isEternalLegal()" in src or (c["parent"] == "Commander"):
            set_rule = "eternal"
            set_codes = [s["code"] for s in sets_list if is_eternal_legal(s["set_type"])]
        elif cls in ("FreeformCommander", "FreeformUnlimitedCommander"):
            set_rule = "all"
            set_codes = [s["code"] for s in sets_list]
        else:
            explicit = []
            for m in re.finditer(r"setCodes\.add\(\s*mage\.sets\.(\w+)\.getInstance\(\)\.getCode\(\)\s*\)", src):
                explicit.append(class_to_code[m.group(1)])
            for m in re.finditer(r'setCodes\.add\(\s*"([^"]+)"\s*\)', src):
                explicit.append(m.group(1))
            if explicit:
                set_rule = "explicit"
                set_codes = explicit

    extract_src = "" if cls in ("HistoricalType2", "SuperType2") else src
    banned = extract_list_adds(extract_src, "banned") if is_constructed else []
    restricted = extract_list_adds(extract_src, "restricted") if is_constructed else []
    single = extract_list_adds(extract_src, "singleCards") if is_constructed else []
    rarities = [m.group(1) for m in re.finditer(r"rarities\.add\(\s*Rarity\.(\w+)\s*\)", extract_src)] if is_constructed else []
    banned_commander = extract_list_adds(extract_src, "bannedCommander") if is_constructed else []
    banned_partner = extract_list_adds(extract_src, "bannedPartner") if is_constructed else []
    banned_companion = extract_list_adds(extract_src, "bannedCompanion") if is_constructed else []

    return {
        "name": config_name,
        "order": order,
        "plain": plain,
        "title": title,
        "short_name": short_name,
        "deck_min": deck_min,
        "sideboard_min": sideboard_min,
        "is_constructed": is_constructed,
        "include_constructed_base_bans": include_base_bans,
        "set_rule": set_rule,
        "set_since": set_since,
        "extra_sets": extra_sets,
        "set_codes": set_codes,
        "banned": banned,
        "restricted": restricted,
        "single": single,
        "rarities": rarities,
        "banned_commander": banned_commander,
        "banned_partner": banned_partner,
        "banned_companion": banned_companion,
    }


def write_formats(
    base_bans: list[str],
    brackets: dict,
    formats: list[dict],
) -> int:
    os.makedirs(DATA_FORMATS, exist_ok=True)
    for old in glob.glob(os.path.join(DATA_FORMATS, "*.toml")):
        os.remove(old)

    # 1. base.toml
    base_lines = [
        "# Base banned list inherited by Constructed formats (from mage.cards.decks.Constructed)",
        'kind = "base"',
        "",
    ]
    base_lines.extend(format_toml_array("banned", base_bans))
    base_lines.append("")
    with open(os.path.join(DATA_FORMATS, "base.toml"), "w", encoding="utf-8") as f:
        f.write("\n".join(base_lines))

    # 2. brackets.toml
    bracket_lines = [
        "# Commander Brackets card groups (from mage.cards.decks.CommanderBrackets and infinite-combos.txt)",
        'kind = "brackets"',
        "",
    ]
    bracket_lines.extend(format_toml_array("game_changers", brackets["game_changers"]))
    bracket_lines.append("")
    bracket_lines.extend(format_toml_array("fast_mana_game_changers", brackets["fast_mana_game_changers"]))
    bracket_lines.append("")
    bracket_lines.extend(format_toml_array("combos", brackets["combos"]))
    bracket_lines.append("")
    with open(os.path.join(DATA_FORMATS, "brackets.toml"), "w", encoding="utf-8") as f:
        f.write("\n".join(bracket_lines))

    # 3. One TOML per format
    written = 2
    for fmt in formats:
        slug = slugify(fmt["name"])
        out_path = os.path.join(DATA_FORMATS, f"{slug}.toml")
        lines = [
            f"# Format definition for {fmt['name']} (generated by rust/tools/export_format_data.py)",
            'kind = "format"',
            f"name = {toml_escape(fmt['name'])}",
            f"order = {fmt['order']}",
            f"plain = {'true' if fmt['plain'] else 'false'}",
            f"title = {toml_escape(fmt['title'])}",
            f"short_name = {toml_escape(fmt['short_name'])}",
            f"deck_min = {fmt['deck_min']}",
            f"sideboard_min = {fmt['sideboard_min']}",
            f"is_constructed = {'true' if fmt['is_constructed'] else 'false'}",
            f"include_constructed_base_bans = {'true' if fmt['include_constructed_base_bans'] else 'false'}",
            f"set_rule = {toml_escape(fmt['set_rule'])}",
        ]
        if fmt["set_since"]:
            lines.append(f"set_since = {toml_escape(fmt['set_since'])}")
        if fmt["extra_sets"]:
            lines.extend(format_toml_array("extra_sets", fmt["extra_sets"]))
        if fmt["set_rule"] == "explicit":
            lines.extend(format_toml_array("set_codes", fmt["set_codes"]))
        lines.append("")
        lines.extend(format_toml_array("banned", fmt["banned"]))
        lines.extend(format_toml_array("restricted", fmt["restricted"]))
        lines.extend(format_toml_array("single", fmt["single"]))
        lines.extend(format_toml_array("rarities", fmt["rarities"]))
        if fmt["banned_commander"]:
            lines.extend(format_toml_array("banned_commander", fmt["banned_commander"]))
        if fmt["banned_partner"]:
            lines.extend(format_toml_array("banned_partner", fmt["banned_partner"]))
        if fmt["banned_companion"]:
            lines.extend(format_toml_array("banned_companion", fmt["banned_companion"]))
        lines.append("")
        with open(out_path, "w", encoding="utf-8") as f:
            f.write("\n".join(lines))
        written += 1

    return written


def parse_cube(fqcn: str, order: int) -> dict:
    cls = fqcn.split(".")[-1]
    path = os.path.join(CUBES_DIR, f"{cls}.java")
    src = strip_java_comments(open(path, encoding="utf-8").read())

    # Match super(name, updateInfo, y, m, d) or super(name)
    m5 = re.search(
        r'super\(\s*"((?:[^"\\]|\\.)*)"\s*,\s*"((?:[^"\\]|\\.)*)"\s*,\s*(\d+)\s*,\s*(\d+)\s*,\s*(\d+)\s*\)',
        src,
    )
    if m5:
        base_name = unescape_java_string(m5.group(1))
        update_info = unescape_java_string(m5.group(2))
        y, m, d = int(m5.group(3)), int(m5.group(4)), int(m5.group(5))
    else:
        m1 = re.search(r'super\(\s*"((?:[^"\\]|\\.)*)"\s*\)', src)
        if not m1:
            raise RuntimeError(f"Could not parse DraftCube super() in {path}")
        base_name = unescape_java_string(m1.group(1))
        update_info = ""
        y = m = d = 0

    extra = []
    if update_info:
        extra.append(update_info)
    if y != 0:
        extra.append(f"{y:04d} {MONTH_NAMES[m]}")
    full_name = f"{base_name} ({', '.join(extra)})" if extra else base_name

    cards = [
        unescape_java_string(cm.group(1))
        for cm in re.finditer(r'cubeCards\.add\(\s*new\s+(?:DraftCube\.)?CardIdentity\(\s*"((?:[^"\\]|\\.)*)"', src)
    ]

    return {
        "name": full_name,
        "order": order,
        "cards": cards,
    }


def write_cubes(cubes: list[dict]) -> int:
    os.makedirs(DATA_CUBES, exist_ok=True)
    for old in glob.glob(os.path.join(DATA_CUBES, "*.json")):
        os.remove(old)

    written = 0
    for cube in cubes:
        slug = slugify(cube["name"])
        out_path = os.path.join(DATA_CUBES, f"{slug}.json")
        with open(out_path, "w", encoding="utf-8") as f:
            json.dump(cube, f, indent=2, ensure_ascii=False)
            f.write("\n")
        written += 1
    return written


def main() -> None:
    tree = ET.parse(CONFIG_XML)
    root = tree.getroot()
    today = datetime.date.today()

    sets_list, class_to_code = parse_expansion_sets()
    booster_files = write_boosters(sets_list)

    base_bans = parse_constructed_base_bans()
    brackets = parse_brackets()
    classes = load_deck_class_hierarchy()

    formats = []
    for idx, elem in enumerate(root.findall("./deckTypes/deckType")):
        formats.append(
            parse_format(
                elem.attrib["name"],
                elem.attrib["className"],
                idx,
                classes,
                sets_list,
                class_to_code,
                today,
            )
        )
    format_files = write_formats(base_bans, brackets, formats)

    cubes = []
    for idx, elem in enumerate(root.findall("./draftCubes/draftCube")):
        cubes.append(parse_cube(elem.attrib["className"], idx))
    cube_files = write_cubes(cubes)

    print(
        f"Exported {len(sets_list)} sets ({booster_files} TOML files), "
        f"{len(formats)} formats + base + brackets ({format_files} TOML files), "
        f"{len(cubes)} cubes ({cube_files} JSON files)."
    )


if __name__ == "__main__":
    main()
