#!/usr/bin/env python3
"""Generate and verify the 1,200-deck Phase 8 training suite (`archbench/constructed-train-1200`)
with strict zero deck overlap against `constructed-2` and `constructed-ood-1`, and strict zero
non-basic card overlap across ALL 1,200 decks against `archbench/constructed-ood-1`.

Builds 1,200 quality-gated, Karsten-manabase 60-card decks in `Mage.Server/career-src/train-1200/`
strictly from the 16,483 verified cards in `card_registry_32k.txt` minus all non-basic cards in
`constructed-ood-1`:
  - 758 balanced Constructed, Tribal, Limited-curve, and Brawl/Singleton decks across all
    mono/2-color/3-color identities
  - +442 Phase 8 targeted strategic archetypes directly addressing Big-Mana, Ramp, Landfall,
    Reanimator, Vehicles/Crew, Dragons, Angels/Lifegain, and Draw-Go Control:
      * 90 `bigmana_ramp` Constructed decks (dorks, land-ramp, Treasures, 5-8 MV haymakers & PWs)
      * 65 `landfall` Synergy decks (fetchlands + land-ramp + Landfall / extra-land payoffs)
      * 65 `reanimator` Graveyard decks (self-mill/surveil/looters + reanimation + 6-8 MV bombs)
      * 60 `vehicles` Crew/Midrange decks (6-8 Vehicles + high-power crew pilots & recursion)
      * 62 `dragons_angels` Aerial Big-Mana decks (32 Dragon Ramp/Midrange + 30 Angel Lifegain)
      * 60 `hard_control` Draw-Go / Sweeper / Planeswalker Control decks
      * 40 `brawl_bigmana` & `limited_ramp` Singleton/Limited Ramp & Graveyard decks
"""

import argparse
import gzip
import json
import os
import random
import re
import subprocess
import tempfile
import time
from collections import Counter, defaultdict
from pathlib import Path

BASICS = {"W": "Plains", "U": "Island", "B": "Swamp", "R": "Mountain", "G": "Forest"}
ALL_BASIC_NAMES = {
    "Plains",
    "Island",
    "Swamp",
    "Mountain",
    "Forest",
    "Wastes",
    "Snow-Covered Plains",
    "Snow-Covered Island",
    "Snow-Covered Swamp",
    "Snow-Covered Mountain",
    "Snow-Covered Forest",
}
COLOR_SET = {"W", "U", "B", "R", "G"}

MONO = [["W"], ["U"], ["B"], ["R"], ["G"]]
GUILDS = [
    ["W", "U"],
    ["U", "B"],
    ["B", "R"],
    ["R", "G"],
    ["G", "W"],
    ["W", "B"],
    ["U", "R"],
    ["B", "G"],
    ["R", "W"],
    ["G", "U"],
]
TRIS = [
    ["W", "U", "B"],
    ["U", "B", "R"],
    ["B", "R", "G"],
    ["R", "G", "W"],
    ["G", "W", "U"],
    ["W", "B", "G"],
    ["U", "R", "W"],
    ["B", "G", "U"],
    ["R", "W", "B"],
    ["G", "U", "R"],
]

ARCHETYPES = {
    "aggro": {
        "base_lands": 21,
        "land_band": (20, 22),
        "tapped_cap": 4,
        "c_lo": 19,
        "c_mid": 7,
        "c_hi": 0,
        "rem": 5,
        "burn": 5,
        "cnt": 0,
        "swp": 0,
        "pmp": 3,
        "drw": 0,
        "rmp": 0,
        "copies": (4, 3, 2),
        "slice_mult": 5,
        "min_early": 14,
        "aggressive": True,
    },
    "gowide": {
        "base_lands": 22,
        "land_band": (20, 22),
        "tapped_cap": 4,
        "c_lo": 18,
        "c_mid": 9,
        "c_hi": 0,
        "rem": 4,
        "burn": 2,
        "cnt": 0,
        "swp": 0,
        "pmp": 4,
        "drw": 1,
        "rmp": 0,
        "copies": (4, 3, 2),
        "slice_mult": 5,
        "min_early": 13,
        "aggressive": True,
    },
    "tempo": {
        "base_lands": 21,
        "land_band": (20, 22),
        "tapped_cap": 4,
        "c_lo": 13,
        "c_mid": 6,
        "c_hi": 0,
        "rem": 6,
        "burn": 3,
        "cnt": 6,
        "swp": 0,
        "pmp": 1,
        "drw": 4,
        "rmp": 0,
        "copies": (4, 3, 2),
        "slice_mult": 5,
        "min_early": 13,
        "aggressive": True,
    },
    "midrange": {
        "base_lands": 24,
        "land_band": (23, 24),
        "tapped_cap": 8,
        "c_lo": 8,
        "c_mid": 12,
        "c_hi": 4,
        "rem": 7,
        "burn": 1,
        "cnt": 0,
        "swp": 0,
        "pmp": 0,
        "drw": 4,
        "rmp": 0,
        "copies": (4, 3, 2),
        "slice_mult": 6,
        "min_early": 8,
        "aggressive": False,
    },
    "bigmana": {
        "base_lands": 25,
        "land_band": (25, 26),
        "tapped_cap": 8,
        "c_lo": 4,
        "c_mid": 9,
        "c_hi": 9,
        "rem": 5,
        "burn": 0,
        "cnt": 0,
        "swp": 1,
        "pmp": 0,
        "drw": 2,
        "rmp": 5,
        "copies": (4, 3, 2),
        "slice_mult": 6,
        "min_early": 7,
        "aggressive": False,
    },
    "bigmana_ramp": {
        "base_lands": 25,
        "land_band": (25, 26),
        "tapped_cap": 8,
        "c_lo": 4,
        "c_mid": 7,
        "c_hi": 10,
        "rem": 4,
        "burn": 0,
        "cnt": 0,
        "swp": 1,
        "pmp": 0,
        "drw": 2,
        "rmp": 8,
        "copies": (4, 3, 2),
        "slice_mult": 6,
        "min_early": 8,
        "aggressive": False,
    },
    "landfall": {
        "base_lands": 25,
        "land_band": (25, 26),
        "tapped_cap": 6,
        "c_lo": 8,
        "c_mid": 10,
        "c_hi": 5,
        "rem": 5,
        "burn": 0,
        "cnt": 0,
        "swp": 0,
        "pmp": 1,
        "drw": 1,
        "rmp": 6,
        "copies": (4, 3, 2),
        "slice_mult": 6,
        "min_early": 9,
        "aggressive": False,
        "use_fetches": True,
    },
    "reanimator": {
        "base_lands": 24,
        "land_band": (24, 25),
        "tapped_cap": 8,
        "c_lo": 5,
        "c_mid": 5,
        "c_hi": 8,
        "rem": 6,
        "burn": 0,
        "cnt": 0,
        "swp": 1,
        "pmp": 0,
        "drw": 2,
        "rmp": 0,
        "reanim": 6,
        "enabler": 6,
        "copies": (4, 3, 2),
        "slice_mult": 6,
        "min_early": 8,
        "aggressive": False,
    },
    "vehicles": {
        "base_lands": 23,
        "land_band": (23, 24),
        "tapped_cap": 5,
        "c_lo": 11,
        "c_mid": 9,
        "c_hi": 2,
        "rem": 6,
        "burn": 1,
        "cnt": 0,
        "swp": 0,
        "pmp": 0,
        "drw": 1,
        "rmp": 0,
        "veh": 7,
        "copies": (4, 3, 2),
        "slice_mult": 6,
        "min_early": 10,
        "aggressive": True,
    },
    "control": {
        "base_lands": 26,
        "land_band": (25, 26),
        "tapped_cap": 8,
        "c_lo": 2,
        "c_mid": 5,
        "c_hi": 5,
        "rem": 9,
        "burn": 0,
        "cnt": 6,
        "swp": 3,
        "pmp": 0,
        "drw": 4,
        "rmp": 0,
        "copies": (4, 3, 2),
        "slice_mult": 6,
        "min_early": 7,
        "aggressive": False,
    },
    "hard_control": {
        "base_lands": 26,
        "land_band": (25, 26),
        "tapped_cap": 8,
        "c_lo": 2,
        "c_mid": 4,
        "c_hi": 5,
        "rem": 9,
        "burn": 0,
        "cnt": 7,
        "swp": 4,
        "pmp": 0,
        "drw": 4,
        "rmp": 0,
        "copies": (4, 3, 2),
        "slice_mult": 6,
        "min_early": 7,
        "aggressive": False,
    },
    "tribal": {
        "base_lands": 22,
        "land_band": (21, 23),
        "tapped_cap": 4,
        "c_lo": 16,
        "c_mid": 11,
        "c_hi": 2,
        "rem": 5,
        "burn": 1,
        "cnt": 0,
        "swp": 0,
        "pmp": 2,
        "drw": 1,
        "rmp": 0,
        "copies": (4, 3, 2),
        "slice_mult": 5,
        "min_early": 12,
        "aggressive": True,
    },
    "tribal_big": {
        "base_lands": 25,
        "land_band": (24, 25),
        "tapped_cap": 7,
        "c_lo": 6,
        "c_mid": 10,
        "c_hi": 8,
        "rem": 6,
        "burn": 1,
        "cnt": 0,
        "swp": 1,
        "pmp": 0,
        "drw": 2,
        "rmp": 3,
        "copies": (4, 3, 2),
        "slice_mult": 6,
        "min_early": 8,
        "aggressive": False,
    },
    "limited_aggro": {
        "base_lands": 23,
        "land_band": (22, 23),
        "tapped_cap": 4,
        "c_lo": 14,
        "c_mid": 11,
        "c_hi": 2,
        "rem": 5,
        "burn": 2,
        "cnt": 0,
        "swp": 0,
        "pmp": 3,
        "drw": 0,
        "rmp": 0,
        "copies": (2, 1, 1),
        "slice_mult": 8,
        "min_early": 10,
        "aggressive": True,
    },
    "limited_mid": {
        "base_lands": 24,
        "land_band": (23, 24),
        "tapped_cap": 6,
        "c_lo": 9,
        "c_mid": 13,
        "c_hi": 5,
        "rem": 5,
        "burn": 0,
        "cnt": 0,
        "swp": 0,
        "pmp": 2,
        "drw": 2,
        "rmp": 0,
        "copies": (2, 1, 1),
        "slice_mult": 8,
        "min_early": 8,
        "aggressive": False,
    },
    "limited_ramp": {
        "base_lands": 25,
        "land_band": (24, 25),
        "tapped_cap": 7,
        "c_lo": 6,
        "c_mid": 10,
        "c_hi": 8,
        "rem": 5,
        "burn": 0,
        "cnt": 0,
        "swp": 0,
        "pmp": 1,
        "drw": 2,
        "rmp": 4,
        "copies": (2, 1, 1),
        "slice_mult": 8,
        "min_early": 8,
        "aggressive": False,
        "use_fetches": True,
    },
    "limited_ctrl": {
        "base_lands": 25,
        "land_band": (24, 25),
        "tapped_cap": 7,
        "c_lo": 5,
        "c_mid": 10,
        "c_hi": 6,
        "rem": 7,
        "burn": 0,
        "cnt": 2,
        "swp": 2,
        "pmp": 0,
        "drw": 3,
        "rmp": 0,
        "copies": (2, 1, 1),
        "slice_mult": 8,
        "min_early": 7,
        "aggressive": False,
    },
    "brawl_aggro": {
        "base_lands": 24,
        "land_band": (24, 25),
        "tapped_cap": 4,
        "c_lo": 15,
        "c_mid": 11,
        "c_hi": 2,
        "rem": 4,
        "burn": 2,
        "cnt": 0,
        "swp": 0,
        "pmp": 1,
        "drw": 1,
        "rmp": 0,
        "copies": (1,),
        "slice_mult": 10,
        "min_early": 10,
        "aggressive": True,
    },
    "brawl_mid": {
        "base_lands": 24,
        "land_band": (24, 25),
        "tapped_cap": 8,
        "c_lo": 9,
        "c_mid": 12,
        "c_hi": 5,
        "rem": 6,
        "burn": 0,
        "cnt": 1,
        "swp": 1,
        "pmp": 0,
        "drw": 2,
        "rmp": 0,
        "copies": (1,),
        "slice_mult": 10,
        "min_early": 8,
        "aggressive": False,
    },
    "brawl_ramp": {
        "base_lands": 25,
        "land_band": (24, 25),
        "tapped_cap": 8,
        "c_lo": 5,
        "c_mid": 9,
        "c_hi": 9,
        "rem": 5,
        "burn": 0,
        "cnt": 0,
        "swp": 1,
        "pmp": 0,
        "drw": 2,
        "rmp": 4,
        "copies": (1,),
        "slice_mult": 10,
        "min_early": 7,
        "aggressive": False,
        "use_fetches": True,
    },
    "brawl_bigmana": {
        "base_lands": 25,
        "land_band": (25, 26),
        "tapped_cap": 8,
        "c_lo": 4,
        "c_mid": 8,
        "c_hi": 10,
        "rem": 5,
        "burn": 0,
        "cnt": 0,
        "swp": 1,
        "pmp": 0,
        "drw": 2,
        "rmp": 5,
        "copies": (1,),
        "slice_mult": 10,
        "min_early": 7,
        "aggressive": False,
        "use_fetches": True,
    },
    "brawl_ctrl": {
        "base_lands": 25,
        "land_band": (24, 25),
        "tapped_cap": 8,
        "c_lo": 4,
        "c_mid": 7,
        "c_hi": 6,
        "rem": 8,
        "burn": 0,
        "cnt": 4,
        "swp": 3,
        "pmp": 0,
        "drw": 3,
        "rmp": 0,
        "copies": (1,),
        "slice_mult": 10,
        "min_early": 7,
        "aggressive": False,
    },
}

TRIBAL_SPECS = [
    (["W"], "Human", 3),
    (["G", "W"], "Human", 3),
    (["R", "W"], "Human", 2),
    (["W"], "Soldier", 2),
    (["W", "U"], "Soldier", 2),
    (["U", "R"], "Wizard", 3),
    (["U"], "Wizard", 2),
    (["G"], "Elf", 3),
    (["B", "G"], "Elf", 2),
    (["B"], "Vampire", 2),
    (["W", "B"], "Vampire", 2),
    (["B", "R"], "Vampire", 2),
    (["B"], "Zombie", 2),
    (["U", "B"], "Zombie", 2),
    (["R"], "Goblin", 2),
    (["B", "R"], "Goblin", 1),
    (["W", "U"], "Spirit", 1),
    (["U", "B"], "Rogue", 1),
    (["R", "G"], "Warrior", 1),
]

MANA_SYM_RE = re.compile(r"\{([^}]+)\}")
REM_PAREN_RE = re.compile(r"\([^)]*\)")
WARD_COST_RE = re.compile(r"\bward\s+(?:\{[^}]+\})+", re.I)

DEAD_RULES_RE = re.compile(
    r"outside the game|command tower|your commander|choose a background|partner with|"
    r"\bante\b|conspiracy|contraption|attraction|sticker|"
    r"enchant player|enchant artifact|enchant enchantment|enchant planeswalker|"
    r"enchant land(?! you control.*add)|"
    r"target (?:white|blue|black|red|green|multicolored|monocolored|colorless|snow) |"
    r"protection from (?:white|blue|black|red|green)\b",
    re.I,
)

TRIBES_WATCH = (
    "human", "soldier", "wizard", "cleric", "rogue", "elf", "elves", "vampire",
    "zombie", "knight", "elemental", "bird", "spirit", "beast", "goblin",
    "merfolk", "dragon", "angel", "demon", "dinosaur", "sliver", "ally",
    "pirate", "cat", "dog", "rat", "faerie", "kithkin", "treefolk", "dwarf",
    "samurai", "ninja", "shaman", "druid", "berserker", "artificer",
)
TRIBE_PAYOFF_RE = re.compile(
    r"(?:other |target |each |whenever you cast an? |search your library for an? )("
    + "|".join(TRIBES_WATCH)
    + r")s?\b",
    re.I,
)


def fnv64(text: str) -> str:
    h = 0xCBF29CE484222325
    for b in text.encode("utf-8"):
        h ^= b
        h = (h * 0x100000001B3) & 0xFFFFFFFFFFFFFFFF
    return f"{h:016x}"


def parse_deck_cards(text: str) -> Counter:
    c = Counter()
    for line in text.splitlines():
        s = line.strip()
        if not s or s.startswith("#") or s.startswith("//") or s.startswith("SB:"):
            continue
        parts = s.split(None, 1)
        if len(parts) == 2 and parts[0].isdigit():
            c[parts[1].strip()] += int(parts[0])
    return c


def jaccard_nonbasic(a: Counter, b: Counter) -> float:
    sa = {k for k in a if k not in ALL_BASIC_NAMES}
    sb = {k for k in b if k not in ALL_BASIC_NAMES}
    if not sa or not sb:
        return 0.0
    return len(sa & sb) / len(sa | sb)


def parse_cost_pips(cost_syms):
    raw = "".join(cost_syms) if isinstance(cost_syms, list) else str(cost_syms or "")
    pips = {c: 0.0 for c in "WUBRG"}
    has_x = False
    has_c = False
    cols = set()
    for sym in MANA_SYM_RE.findall(raw.upper()):
        parts = sym.split("/")
        if len(parts) == 1:
            p = parts[0]
            if p in ("X", "Y", "Z"):
                has_x = True
            elif p == "C":
                has_c = True
            elif p in COLOR_SET:
                pips[p] += 1.0
                cols.add(p)
        else:
            c_parts = [p for p in parts if p in COLOR_SET]
            if "C" in parts:
                has_c = True
            for cp in c_parts:
                cols.add(cp)
                pips[cp] += 1.0 / max(1, len(c_parts))
    return pips, has_x, has_c, cols


def extract_rules_colors_and_c(view):
    chunks = list(view.get("rules") or []) + list(view.get("rightSplitRules") or [])
    bf = view.get("secondCardFace")
    if isinstance(bf, dict):
        chunks += list(bf.get("rules") or [])
    cleaned = WARD_COST_RE.sub("", REM_PAREN_RE.sub("", " ".join(chunks)))
    cols = set()
    has_act_c = False
    for line in cleaned.splitlines():
        if ":" in line:
            lhs = line.split(":", 1)[0]
            for sym in MANA_SYM_RE.findall(lhs.upper()):
                if "C" in sym.split("/"):
                    has_act_c = True
        for sym in MANA_SYM_RE.findall(line.upper()):
            for p in sym.split("/"):
                if p in COLOR_SET:
                    cols.add(p)
    return cols, has_act_c


def enrich_card(c, view):
    v = view if isinstance(view, dict) else {}
    nm = c["name"]
    rules_all = " ".join(
        list(v.get("rules") or [])
        + list(v.get("rightSplitRules") or [])
        + (list(v["secondCardFace"].get("rules") or []) if isinstance(v.get("secondCardFace"), dict) else [])
    )
    rules_clean = REM_PAREN_RE.sub("", rules_all).lower()
    subtypes = list(c.get("subtypes") or [])

    if c["is_land"]:
        tapped = (
            ("enters tapped" in rules_clean or "enters the battlefield tapped" in rules_clean)
            and ("unless" not in rules_clean)
            and ("pay 2 life" not in rules_clean)
            and ("pay 3 life" not in rules_clean)
        )
        is_basic_fetch = bool(
            re.search(
                r"sacrifice [^\n.:]*: search your library for a basic land card|"
                r"when .* enters.*sacrifice it.*search your library for a basic",
                rules_clean,
            )
            and "pay 1 life" not in rules_clean
        )
        rules_cols, has_act_c = extract_rules_colors_and_c(v)
        return {
            **c,
            "enters_tapped": bool(tapped),
            "is_basic_fetch": is_basic_fetch,
            "full_ci": set(c.get("land_colors") or []) | rules_cols,
            "dead": bool(has_act_c or DEAD_RULES_RE.search(rules_clean) or "command" in nm.lower()),
        }

    left_syms = list(v.get("manaCostLeftStr") or [])
    if not left_syms:
        return {**c, "dead": True}

    pips_l, has_x, has_c_l, cols_l = parse_cost_pips(left_syms)
    _, _, has_c_r1, cols_r1 = parse_cost_pips(v.get("manaCostRightStr") or [])
    _, _, has_c_r2, cols_r2 = parse_cost_pips(v.get("rightSplitCostsStr") or "")
    _, _, _, cols_ci = parse_cost_pips(v.get("originalColorIdentity") or "")
    rules_cols, has_act_c = extract_rules_colors_and_c(v)

    full_ci = set(c["colors"]) | cols_l | cols_r1 | cols_r2 | cols_ci | rules_cols
    if has_c_l or has_c_r1 or has_c_r2 or has_act_c:
        return {**c, "dead": True}
    if DEAD_RULES_RE.search(rules_clean):
        return {**c, "dead": True}

    mv = int(c["mv"])
    is_vehicle = "Vehicle" in subtypes
    if mv <= 0 or mv > 8:
        return {**c, "dead": True}

    is_defender = bool("Wall" in subtypes or re.search(r"\bdefender\b|can't attack\b", rules_clean))
    is_ramp = bool(
        re.search(
            r"add \{[wubrg]\}|add one mana|add two mana|search your library for a[^\n.]*land[^\n.]*onto the battlefield|"
            r"create a[^\n.]*treasure token|play an additional land",
            rules_clean,
        )
    )
    is_landfall = bool(
        re.search(r"landfall|whenever a land (?:you control )?enters|play an additional land", rules_clean)
    )
    is_reanim = bool(
        re.search(
            r"return target [^\n.]*(?:creature|permanent|vehicle|artifact) card[^\n.]*from (?:your |a )?graveyard to the battlefield",
            rules_clean,
        )
    )
    is_gy_enabler = bool(
        mv <= 3
        and re.search(
            r"\bmill (?:two|three|four|five|\d+) card|\bsurveil [2-9]\b|put the rest into your graveyard|"
            r"discard (?:a|two) cards?,? then draw|draw (?:a|two) cards?,? then discard",
            rules_clean,
        )
    )
    is_tokens = bool(re.search(r"create (?:a|two|three|four|x|\d+) [^\n.]*creature token", rules_clean))
    is_draw = bool(
        c["draw"]
        or re.search(
            r"draw (?:a|two|three|x|\d+) card|exile the top [^\n.]*you may play|look at the top [^\n.]*into your hand",
            rules_clean,
        )
    )
    is_removal = bool(
        c["removal"]
        or re.search(
            r"destroy target (?:creature|permanent|nonland)|exile target (?:creature|permanent|nonland)|"
            r"deals \d+ damage to target creature|deals \d+ damage to any target|"
            r"target creature gets -\d+/-\d+|target opponent sacrifices a creature|"
            r"fights? target creature|return target (?:creature|nonland permanent) [^\n.]*to its owner's hand",
            rules_clean,
        )
    )
    is_burn = bool(
        c["face"]
        or re.search(
            r"deals \d+ damage to any target|deals \d+ damage to target player|each opponent loses \d+ life",
            rules_clean,
        )
    )
    is_equip_or_aura = bool("Equipment" in subtypes or "Aura" in subtypes)

    # Reject MV==8 unless it is a genuine Big-Mana / Reanimator / Vehicle bomb
    if mv == 8 and not (is_vehicle or c["is_pw"] or c["sweeper"] or (c["is_creature"] and int(c["power"]) >= 5)):
        return {**c, "dead": True}

    tribal_dep = None
    m_tr = TRIBE_PAYOFF_RE.search(rules_clean)
    if m_tr:
        tr_word = m_tr.group(1).lower()
        if tr_word == "elves":
            tr_word = "elf"
        if f"{tr_word} creature token" not in rules_clean:
            tribal_dep = tr_word.capitalize()

    crew_val = 0
    if is_vehicle:
        m_crew = re.search(r"\bcrew (\d+)", rules_all, re.I)
        crew_val = int(m_crew.group(1)) if m_crew else 3
        if crew_val > 5:
            return {**c, "dead": True}

    if c["is_creature"]:
        p, t = int(c["power"]), int(c["toughness"])
        has_counter_body = "enters with" in rules_clean or "enters the battlefield with" in rules_clean
        if p <= 0 and not is_ramp and not is_defender and not has_counter_body:
            return {**c, "dead": True}
        if t <= 0 and not has_counter_body:
            return {**c, "dead": True}
        if has_x and mv <= 1 and "enters with x" not in rules_clean:
            return {**c, "dead": True}
    else:
        if has_x and mv <= 2 and not (is_burn or is_removal or c["counter"] or is_draw or is_tokens):
            return {**c, "dead": True}
        has_real_role = (
            is_removal
            or c["sweeper"]
            or is_burn
            or c["counter"]
            or is_draw
            or is_ramp
            or is_tokens
            or c["is_pw"]
            or c["pump"]
            or is_vehicle
            or is_reanim
            or is_gy_enabler
            or is_landfall
        )
        if not has_real_role:
            return {**c, "dead": True}
        if "Equipment" in subtypes and re.search(r"equip \{[4-9]\}", rules_clean):
            return {**c, "dead": True}

    has_lifelink = "lifelink" in rules_clean or "whenever you gain life" in rules_clean
    has_deathtouch = "deathtouch" in rules_clean
    has_menace = "menace" in rules_clean
    has_vigilance = "vigilance" in rules_clean
    has_first_strike = "first strike" in rules_clean or "double strike" in rules_clean
    enters_tapped_drawback = "enters tapped" in rules_clean or "enters the battlefield tapped" in rules_clean

    return {
        **c,
        "dead": False,
        "full_ci": full_ci,
        "pips": pips_l,
        "has_x": has_x,
        "is_defender": is_defender,
        "is_ramp": is_ramp,
        "is_landfall": is_landfall,
        "is_reanim": is_reanim,
        "is_gy_enabler": is_gy_enabler,
        "is_vehicle": is_vehicle,
        "crew_val": crew_val,
        "is_tokens": is_tokens,
        "is_draw": is_draw,
        "is_removal": is_removal,
        "is_burn": is_burn,
        "is_equip_or_aura": is_equip_or_aura,
        "tribal_dep": tribal_dep,
        "lifelink": has_lifelink,
        "deathtouch": has_deathtouch,
        "menace": has_menace,
        "vigilance": has_vigilance,
        "first_strike": has_first_strike,
        "etb_tapped": enters_tapped_drawback,
    }


def card_score(c, arch_name: str, focus_tribe=None) -> float:
    mv = max(1, int(c["mv"]))
    aggressive = ARCHETYPES[arch_name]["aggressive"]

    if c["is_creature"]:
        if c["is_defender"] and aggressive:
            return -20.0
        p, t = max(0, int(c["power"])), max(1, int(c["toughness"]))
        stat_rate = min(2.30, (1.15 * p + 0.85 * t) / max(1.25, float(mv)))
        bonus = 0.0
        if c["flying"]:
            bonus += 0.30
        if c["haste"]:
            bonus += 0.35 if aggressive else 0.18
        if c["flash"]:
            bonus += 0.25
        if c["menace"] or c["first_strike"]:
            bonus += 0.22
        if c["trample"] or c["lifelink"] or c["deathtouch"] or c["vigilance"]:
            bonus += 0.20
        if c["is_removal"] or c["is_draw"] or c["is_tokens"]:
            bonus += 0.42
        if c["is_ramp"] and not aggressive:
            bonus += 0.55 if ("bigmana" in arch_name or "ramp" in arch_name or arch_name == "landfall") else 0.35
        if c["is_landfall"] and arch_name in ("landfall", "limited_ramp", "brawl_ramp"):
            bonus += 0.85
        if c["is_reanim"] and arch_name == "reanimator":
            bonus += 0.80
        if c["is_gy_enabler"] and arch_name in ("reanimator", "vehicles"):
            bonus += 0.65
        if arch_name == "vehicles" and mv <= 3 and p >= 3:
            bonus += 0.45
        if arch_name == "reanimator" and mv >= 6 and p >= 5:
            bonus += 0.65
        if c["etb_tapped"]:
            bonus -= 0.35 if aggressive else 0.15
        if focus_tribe:
            if focus_tribe in (c.get("subtypes") or []):
                bonus += 0.75
            if c.get("tribal_dep") == focus_tribe:
                bonus += 0.90
            if focus_tribe == "Angel" and c["lifelink"]:
                bonus += 0.35
        elif c.get("tribal_dep") is not None:
            bonus -= 0.75
        return stat_rate + bonus

    if focus_tribe and c.get("tribal_dep") == focus_tribe:
        tribe_bonus = 0.85
    elif c.get("tribal_dep") is not None:
        return -15.0
    else:
        tribe_bonus = 0.0

    if c["is_vehicle"]:
        if arch_name not in ("vehicles", "reanimator"):
            return -5.0
        vp = max(2, int(c.get("power") or 3))
        vt = max(2, int(c.get("toughness") or 3))
        vscore = min(2.4, (vp + 0.7 * vt) / max(1.5, float(mv))) + (0.45 if c["is_tokens"] or c["is_draw"] or c["is_ramp"] else 0.15)
        if c["flying"] or c["trample"] or c["haste"]:
            vscore += 0.30
        return vscore + tribe_bonus

    s = 0.55 + tribe_bonus
    if c["is_pw"]:
        s += 1.40
    if c["sweeper"]:
        s += 1.40 if not aggressive else -1.0
    if c["is_removal"]:
        s += 1.15 + (0.30 if mv <= 2 else 0.0) + (0.22 if c["is_instant"] else 0.0)
    if c["counter"]:
        s += 1.15 + (0.30 if mv <= 2 else 0.0)
    if c["is_burn"]:
        s += 1.05 + (0.28 if mv <= 2 else 0.0) + (0.18 if c["is_instant"] else 0.0)
    if c["is_draw"]:
        s += 0.95 + (0.20 if mv <= 3 else 0.0) + (0.15 if c["is_instant"] else 0.0)
    if c["is_tokens"]:
        s += 0.98 + (0.25 if arch_name in ("gowide", "vehicles") else 0.0)
    if c["is_ramp"]:
        s += (1.20 if ("bigmana" in arch_name or "ramp" in arch_name or arch_name == "landfall") else 0.45) + (
            0.25 if mv <= 2 else 0.0
        )
    if c["is_landfall"] and arch_name == "landfall":
        s += 1.10
    if c["is_reanim"]:
        s += 1.45 if arch_name == "reanimator" else -2.0
    if c["is_gy_enabler"]:
        s += 1.10 if arch_name == "reanimator" else 0.15
    if c["pump"] and not (c["is_removal"] or c["is_burn"] or c["is_draw"]):
        s += 0.75 if aggressive else 0.20
    if mv >= 6 and not (
        c["sweeper"]
        or c["is_pw"]
        or c["is_reanim"]
        or "bigmana" in arch_name
        or "ramp" in arch_name
        or arch_name == "reanimator"
    ):
        s -= 0.45
    return s


def compute_target_lands(arch_name: str, picked: Counter, by_name: dict) -> int:
    spec = ARCHETYPES[arch_name]
    lo, hi = spec["land_band"]
    tot_spells = max(1, sum(picked.values()))
    avg_mv = sum(by_name[nm]["mv"] * cnt for nm, cnt in picked.items()) / float(tot_spells)
    if lo == 20 and hi == 22:
        return 20 if avg_mv < 1.92 else (21 if avg_mv < 2.30 else 22)
    if lo == 21 and hi == 23:
        return 21 if avg_mv < 2.15 else (22 if avg_mv < 2.55 else 23)
    if lo == 22 and hi == 23:
        return 22 if avg_mv < 2.45 else 23
    if lo == 23 and hi == 24:
        return 23 if avg_mv < 2.90 else 24
    if lo == 24 and hi == 25:
        return 24 if avg_mv < 3.05 else 25
    if lo == 25 and hi == 26:
        return 25 if avg_mv < 3.40 else 26
    return spec["base_lands"]


def build_karsten_manabase(rng, colors, arch_name, n_lands, picked, by_name, dual_lands, fetch_lands, used_counts):
    spec = ARCHETYPES[arch_name]
    singleton = spec["copies"] == (1,)
    tapped_cap = spec["tapped_cap"]
    cset = set(colors)

    pip_demand = {col: 1.5 for col in colors}
    for nm, cnt in picked.items():
        card = by_name[nm]
        mv = max(1, card["mv"])
        early_factor = 1.35 if mv <= 2 else (1.15 if mv == 3 else 1.0)
        for col in colors:
            p = card["pips"].get(col, 0.0)
            if p > 0:
                eff_p = p if p <= 1.0 else (1.0 + 1.5 * (p - 1.0))
                pip_demand[col] += cnt * eff_p * early_factor

    lands = Counter()
    sources = {col: 0.0 for col in colors}
    tapped_used = 0
    land_rem = n_lands

    # Landfall / Ramp decks optionally include 2-4 basic-searching fetchlands (triggering double landfall!)
    if spec.get("use_fetches") and fetch_lands:
        elig_fetches = [f for f in fetch_lands if f["full_ci"].issubset(cset)]
        if elig_fetches:
            elig_fetches.sort(key=lambda f: (not f["enters_tapped"], -0.3 * used_counts[f["name"]] + rng.uniform(-1, 1)), reverse=True)
            f_pick = elig_fetches[0]
            f_cnt = 1 if singleton else (2 if "limited" in arch_name else rng.choice([3, 4]))
            f_cnt = min(f_cnt, max(0, land_rem - len(colors) * 3))
            if f_cnt > 0:
                lands[f_pick["name"]] += f_cnt
                land_rem -= f_cnt
                if f_pick["enters_tapped"]:
                    tapped_used += f_cnt
                for col in colors:
                    sources[col] += 0.75 * f_cnt

    if len(colors) >= 2:
        min_basics_total = len(colors) * 2
        if "limited" in arch_name:
            max_duals = 5 if len(colors) == 2 else 8
        elif singleton:
            max_duals = 9 if len(colors) == 2 else 13
        else:
            max_duals = 10 if len(colors) == 2 else 14

        elig_duals = [l for l in dual_lands if len(l["land_colors"]) >= 2 and set(l["land_colors"]).issubset(cset)]

        def dual_priority(l):
            pair_w = sum(pip_demand.get(col, 0.0) for col in l["land_colors"])
            untapped_bonus = 0.0 if l["enters_tapped"] else 25.0
            reuse_pen = 0.35 * used_counts[l["name"]]
            return untapped_bonus + pair_w - reuse_pen + rng.uniform(-3.0, 3.0)

        elig_duals.sort(key=dual_priority, reverse=True)
        duals_added = 0
        for l in elig_duals:
            if duals_added >= max_duals or land_rem <= min_basics_total:
                break
            is_tap = l["enters_tapped"]
            if is_tap and tapped_used >= tapped_cap:
                continue
            cap_card = 1 if singleton else (2 if "limited" in arch_name else 4)
            k = min(cap_card, max_duals - duals_added, land_rem - min_basics_total)
            if is_tap:
                k = min(k, tapped_cap - tapped_used)
            if k <= 0:
                continue
            lands[l["name"]] += k
            duals_added += k
            land_rem -= k
            if is_tap:
                tapped_used += k
            for col in l["land_colors"]:
                if col in sources:
                    sources[col] += k

    for col in colors:
        if land_rem >= len(colors) * 2:
            lands[BASICS[col]] += 2
            sources[col] += 2.0
            land_rem -= 2
        elif land_rem > 0:
            lands[BASICS[col]] += 1
            sources[col] += 1.0
            land_rem -= 1

    tot_demand = sum(pip_demand.values())
    total_sources_goal = max(float(n_lands), sum(sources.values()) + land_rem)
    target_sources = {col: total_sources_goal * (pip_demand[col] / tot_demand) for col in colors}

    while land_rem > 0:
        best_col = max(colors, key=lambda c: (target_sources[c] - sources[c], pip_demand[c]))
        lands[BASICS[best_col]] += 1
        sources[best_col] += 1.0
        land_rem -= 1

    return lands, tapped_used, sources


def simulate_coherence_gate(rng_seed: int, arch_name: str, colors, picked: Counter, lands: Counter, by_name: dict) -> tuple:
    spec = ARCHETYPES[arch_name]
    cset = set(colors)
    n_spells = sum(picked.values())
    n_lands = sum(lands.values())
    if n_spells + n_lands != 60:
        return False, f"size={n_spells + n_lands}"

    lo_b, hi_b = spec["land_band"]
    if not (lo_b <= n_lands <= hi_b):
        return False, f"lands={n_lands} outside {spec['land_band']}"

    tapped_cnt = sum(cnt for nm, cnt in lands.items() if nm in by_name and by_name[nm].get("enters_tapped"))
    if tapped_cnt > spec["tapped_cap"]:
        return False, f"tapped={tapped_cnt} > {spec['tapped_cap']}"

    early_plays = 0
    wincons = 0
    crew_pilots = 0
    for nm, cnt in picked.items():
        c = by_name[nm]
        if not c["full_ci"].issubset(cset):
            return False, f"off_color={nm}"
        if c["mv"] <= 2 and (
            c["is_creature"] or c["is_removal"] or c["is_burn"] or c["is_ramp"] or c["is_draw"] or c["is_gy_enabler"]
        ):
            early_plays += cnt
        if (c["is_creature"] and (c["power"] >= 2 or c["is_landfall"])) or c["is_pw"] or c["is_tokens"] or c["is_vehicle"]:
            wincons += cnt
        if c["is_creature"] and c["power"] >= 2 and c["mv"] <= 4:
            crew_pilots += cnt

    if early_plays < spec["min_early"]:
        return False, f"early={early_plays} < {spec['min_early']}"
    if wincons < 6:
        return False, f"wincons={wincons} < 6"
    if arch_name == "vehicles" and crew_pilots < 12:
        return False, f"pilots={crew_pilots} < 12"

    deck_cards = []
    for nm, cnt in picked.items():
        deck_cards.extend([nm] * cnt)
    for nm, cnt in lands.items():
        deck_cards.extend([nm] * cnt)

    sim_rng = random.Random(rng_seed)
    n_trials = 200
    unplayable = 0

    def hand_playable_by_t3(nine_cards):
        land_cols_avail = Counter()
        total_lands = 0
        spells = []
        for nm in nine_cards:
            if nm in ALL_BASIC_NAMES:
                total_lands += 1
                for col, bnm in BASICS.items():
                    if nm == bnm:
                        land_cols_avail[col] += 1
            elif by_name[nm]["is_land"]:
                total_lands += 1
                if by_name[nm].get("is_basic_fetch"):
                    for col in colors:
                        land_cols_avail[col] += 1
                else:
                    for col in by_name[nm]["land_colors"]:
                        land_cols_avail[col] += 1
            else:
                spells.append(by_name[nm])
        if total_lands < 2 or not spells:
            return False
        mana_cap = min(total_lands, 3)
        for sp in spells:
            if sp["mv"] <= mana_cap:
                ok = True
                for col, req in sp["pips"].items():
                    if req > 0 and land_cols_avail[col] < int(req + 0.49):
                        ok = False
                        break
                if ok:
                    return True
        return False

    for _ in range(n_trials):
        sim_rng.shuffle(deck_cards)
        h7 = deck_cards[:7]
        l7 = sum(1 for nm in h7 if nm in ALL_BASIC_NAMES or by_name[nm]["is_land"])
        if 2 <= l7 <= 5:
            nine = deck_cards[:9]
        else:
            sim_rng.shuffle(deck_cards)
            nine = deck_cards[:8]
        if not hand_playable_by_t3(nine):
            unplayable += 1

    unplayable_rate = unplayable / float(n_trials)
    if unplayable_rate > 0.16:
        return False, f"unplayable_rate={unplayable_rate:.2f}"
    return True, f"ok(unplayable={unplayable_rate:.2f})"


def build_deck(rng, colors, arch_name, roles, dual_lands, fetch_lands, used_counts, focus_tribe=None):
    cset = set(colors)
    spec = ARCHETYPES[arch_name]
    copies = spec["copies"]
    slice_mult = spec["slice_mult"]
    singleton = copies == (1,)
    aggressive = spec["aggressive"]
    by_name = roles["_by_name"]

    def eligible(pool, max_mv=7, min_mv=1, allow_colorless=True):
        out = []
        for c in pool:
            ci = c["full_ci"]
            if not ci.issubset(cset):
                continue
            if not ci and not allow_colorless:
                continue
            if c["mv"] < min_mv or c["mv"] > max_mv:
                continue
            if aggressive and c["is_creature"] and c["is_defender"]:
                continue
            if c["is_vehicle"] and arch_name not in ("vehicles", "reanimator"):
                continue
            if focus_tribe is None and c.get("tribal_dep") is not None:
                if not c["is_creature"]:
                    continue
                if (c["power"] + c["toughness"]) < 2 * c["mv"]:
                    continue
            out.append(c)
        return out

    picked = Counter()
    colorless_used = 0
    equip_aura_used = 0
    colorless_cap = 8 if arch_name == "vehicles" else 4

    def pick_cards(pool, slots, copy_choices=None):
        nonlocal colorless_used, equip_aura_used
        if slots <= 0 or not pool:
            return 0
        cc_use = copy_choices if (copy_choices is not None and not singleton) else copies
        cands = [c for c in pool if c["name"] not in picked]
        if not cands:
            return 0
        scored = []
        for c in cands:
            reuse_pen = 0.45 * used_counts[c["name"]]
            sc = card_score(c, arch_name, focus_tribe=focus_tribe) - reuse_pen + rng.uniform(-0.45, 0.45)
            scored.append((sc, c))
        scored.sort(key=lambda x: x[0], reverse=True)
        top = [c for _, c in scored[: max(36, slots * slice_mult)]]
        rng.shuffle(top)
        top.sort(
            key=lambda c: card_score(c, arch_name, focus_tribe=focus_tribe)
            - 0.30 * used_counts[c["name"]]
            + rng.uniform(-0.5, 0.5),
            reverse=True,
        )
        added = 0
        for c in top:
            if added >= slots:
                break
            rem = slots - added
            if not c["full_ci"] and colorless_used >= colorless_cap:
                continue
            if c["is_equip_or_aura"] and equip_aura_used >= (3 if aggressive else 1):
                continue
            if singleton:
                cnt = 1
            elif c["supertypes"] and "Legendary" in c["supertypes"]:
                cnt = min(rem, rng.choice([1, 2]))
            else:
                cnt = min(rem, rng.choice(cc_use))
            if not c["full_ci"]:
                cnt = min(cnt, colorless_cap - colorless_used)
            if c["is_equip_or_aura"]:
                cnt = min(cnt, (3 if aggressive else 1) - equip_aura_used)
            if cnt <= 0:
                continue
            picked[c["name"]] = cnt
            added += cnt
            if not c["full_ci"]:
                colorless_used += cnt
            if c["is_equip_or_aura"]:
                equip_aura_used += cnt
        return added

    max_hi_mv = 8 if arch_name in ("bigmana_ramp", "reanimator", "brawl_bigmana") else 7
    c_lo = eligible(roles["c_lo"], max_mv=2, min_mv=1)
    c_mid = eligible(roles["c_mid"], max_mv=4, min_mv=3)
    c_hi = eligible(roles["c_hi"], max_mv=max_hi_mv, min_mv=5)
    rem_p = eligible(roles["removal"], max_mv=4 if aggressive else 5, min_mv=1)
    burn_p = eligible(roles["burn"], max_mv=4, min_mv=1)
    cnt_p = eligible(roles["counter"], max_mv=4, min_mv=1)
    swp_p = eligible(roles["sweeper"], max_mv=6, min_mv=3)
    pmp_p = eligible(roles["pump"], max_mv=3, min_mv=1)
    drw_p = eligible(roles["draw"], max_mv=5, min_mv=1)
    rmp_p = eligible(roles["ramp"], max_mv=3, min_mv=1)

    if arch_name == "landfall":
        lf_lo = [c for c in eligible(roles["landfall"], max_mv=2, min_mv=1) if c["is_creature"]]
        lf_mid = eligible(roles["landfall"], max_mv=4, min_mv=3)
        lf_hi = eligible(roles["landfall"], max_mv=7, min_mv=5)
        c_lo = lf_lo + [c for c in c_lo if c not in lf_lo]
        c_mid = lf_mid + [c for c in c_mid if c not in lf_mid]
        c_hi = lf_hi + [c for c in c_hi if c not in lf_hi]

    if arch_name == "reanimator":
        reanim_p = eligible(roles["reanim"], max_mv=6, min_mv=1)
        enab_p = eligible(roles["gy_enabler"], max_mv=3, min_mv=1)
        bombs_p = eligible(roles["c_bomb"], max_mv=8, min_mv=6)
        pick_cards(reanim_p, spec.get("reanim", 6))
        pick_cards(enab_p, spec.get("enabler", 6))
        if bombs_p:
            c_hi = bombs_p + [c for c in c_hi if c not in bombs_p]

    if arch_name == "vehicles":
        veh_p = eligible(roles["vehicle"], max_mv=8, min_mv=2)
        pick_cards(veh_p, spec.get("veh", 7))
        # Prioritize Greasefang-like recursion in WB/BG/WR decks if available
        if "B" in cset or "W" in cset:
            reanim_v = [c for c in eligible(roles["reanim"], max_mv=5, min_mv=1)]
            if reanim_v:
                pick_cards(reanim_v, 2)

    if focus_tribe:
        tr_lo = [c for c in c_lo if focus_tribe in (c.get("subtypes") or []) or c.get("tribal_dep") == focus_tribe]
        tr_mid = [c for c in c_mid if focus_tribe in (c.get("subtypes") or []) or c.get("tribal_dep") == focus_tribe]
        tr_hi = [c for c in c_hi if focus_tribe in (c.get("subtypes") or []) or c.get("tribal_dep") == focus_tribe]
        if len(tr_lo) >= 4:
            c_lo = tr_lo + [c for c in c_lo if c not in tr_lo]
        if len(tr_mid) >= 4:
            c_mid = tr_mid + [c for c in c_mid if c not in tr_mid]
        if len(tr_hi) >= 3:
            c_hi = tr_hi + [c for c in c_hi if c not in tr_hi]

    pick_cards(swp_p, spec["swp"])
    pick_cards(cnt_p, spec["cnt"])
    pick_cards(burn_p, spec["burn"])
    pick_cards(rem_p, spec["rem"])
    pick_cards(rmp_p, spec["rmp"])
    pick_cards(drw_p, spec["drw"])
    pick_cards(c_lo, spec["c_lo"])
    pick_cards(c_mid, spec["c_mid"])
    pick_cards(c_hi, spec["c_hi"])
    if sum(by_name[nm]["is_creature"] * cnt for nm, cnt in picked.items()) >= 14:
        pick_cards(pmp_p, spec["pmp"])

    n_lands = compute_target_lands(arch_name, picked, by_name)
    target_spells = 60 - n_lands
    cur = sum(picked.values())

    if cur < target_spells:
        if aggressive:
            fb = c_lo + c_mid + rem_p + burn_p
        elif "bigmana" in arch_name or "ramp" in arch_name or arch_name == "landfall":
            fb = rmp_p + c_mid + c_hi + rem_p + drw_p
        elif arch_name == "reanimator":
            fb = eligible(roles["gy_enabler"], max_mv=3) + rem_p + c_mid + c_hi + drw_p
        elif "control" in arch_name or "ctrl" in arch_name:
            fb = rem_p + cnt_p + drw_p + c_mid + c_hi
        else:
            fb = c_lo + c_mid + rem_p + drw_p + c_hi
        pick_cards(fb, target_spells - cur)

    cur = sum(picked.values())
    if cur < target_spells:
        max_any = 4 if aggressive else 6
        any_p = eligible(roles["any_spell"], max_mv=max_any, min_mv=1)
        pick_cards(any_p, target_spells - cur)

    n_lands = compute_target_lands(arch_name, picked, by_name)
    target_spells = 60 - n_lands
    while sum(picked.values()) > target_spells:
        candidates_trim = sorted(
            picked.keys(),
            key=lambda nm: (card_score(by_name[nm], arch_name, focus_tribe=focus_tribe), -by_name[nm]["mv"]),
        )
        nm0 = candidates_trim[0]
        if picked[nm0] <= 1:
            del picked[nm0]
        else:
            picked[nm0] -= 1

    if sum(picked.values()) < target_spells:
        any_p = eligible(roles["any_spell"], max_mv=5, min_mv=1)
        pick_cards(any_p, target_spells - sum(picked.values()))

    lands, _, _ = build_karsten_manabase(
        rng, colors, arch_name, n_lands, picked, by_name, dual_lands, fetch_lands, used_counts
    )
    return picked, lands


def build_deck_plan():
    """Constructs the deterministic 1,200-deck Phase 8 plan (758 base + 442 Big-Mana/Synergy/Control)."""
    plan = []

    # === PART A: 758 Balanced Base Pool ===
    mono_archs = {
        "W": ["aggro", "aggro", "aggro", "gowide", "gowide", "gowide", "midrange", "midrange", "midrange", "bigmana", "control", "control"],
        "U": ["tempo", "tempo", "tempo", "tempo", "midrange", "midrange", "midrange", "bigmana", "control", "control", "control", "control"],
        "B": ["aggro", "aggro", "aggro", "midrange", "midrange", "midrange", "midrange", "bigmana", "bigmana", "control", "control", "control"],
        "R": ["aggro", "aggro", "aggro", "aggro", "gowide", "gowide", "gowide", "midrange", "midrange", "midrange", "bigmana", "bigmana"],
        "G": ["aggro", "aggro", "gowide", "gowide", "gowide", "midrange", "midrange", "midrange", "bigmana", "bigmana", "bigmana", "bigmana"],
    }
    for cols in MONO:
        c = cols[0]
        for idx, arch in enumerate(mono_archs[c]):
            plan.append((cols, arch, None, f"mono-{c.lower()}-{arch}-{idx + 1:02d}"))

    guild_archs = [
        "aggro", "aggro", "aggro", "aggro",
        "gowide", "gowide", "gowide",
        "tempo", "tempo", "tempo",
        "midrange", "midrange", "midrange", "midrange",
        "bigmana", "bigmana", "bigmana",
        "control", "control", "control",
    ]
    for cols in GUILDS:
        tag = "".join(cols).lower()
        for idx, arch in enumerate(guild_archs):
            a = arch
            if a == "tempo" and "U" not in cols and "R" not in cols:
                a = "aggro" if idx % 2 == 0 else "midrange"
            if a == "control" and "U" not in cols and "W" not in cols and "B" not in cols:
                a = "midrange" if idx % 2 == 0 else "bigmana"
            plan.append((cols, a, None, f"guild-{tag}-{a}-{idx + 1:02d}"))

    tri_archs = [
        "aggro", "aggro", "gowide", "tempo",
        "midrange", "midrange", "midrange", "midrange",
        "bigmana", "bigmana", "control", "control",
    ]
    for cols in TRIS:
        tag = "".join(cols).lower()
        for idx, arch in enumerate(tri_archs):
            a = arch
            if a == "tempo" and "U" not in cols:
                a = "midrange"
            plan.append((cols, a, None, f"tri-{tag}-{a}-{idx + 1:02d}"))

    for cols, tribe, count in TRIBAL_SPECS:
        tag = "".join(cols).lower()
        for idx in range(count):
            plan.append((cols, "tribal", tribe, f"tribal-{tag}-{tribe.lower()}-{idx + 1:02d}"))

    lim_guild = [
        "limited_aggro", "limited_aggro", "limited_aggro", "limited_aggro",
        "limited_mid", "limited_mid", "limited_mid", "limited_mid", "limited_mid",
        "limited_ctrl", "limited_ctrl", "limited_ctrl",
    ]
    for cols in GUILDS:
        tag = "".join(cols).lower()
        for idx, a in enumerate(lim_guild):
            plan.append((cols, a, None, f"lim-g-{tag}-{a.split('_')[1]}-{idx + 1:02d}"))

    lim_tri = ["limited_aggro", "limited_aggro", "limited_mid", "limited_mid", "limited_ctrl", "limited_ctrl"]
    for cols in TRIS:
        tag = "".join(cols).lower()
        for idx, a in enumerate(lim_tri):
            plan.append((cols, a, None, f"lim-t-{tag}-{a.split('_')[1]}-{idx + 1:02d}"))

    brawl_mono = ["brawl_aggro", "brawl_mid", "brawl_ramp", "brawl_ctrl"]
    for cols in MONO:
        c = cols[0]
        for idx, a in enumerate(brawl_mono):
            eff = "brawl_mid" if (a == "brawl_ctrl" and c in ("R", "G")) else a
            plan.append((cols, eff, None, f"brawl-m-{c.lower()}-{eff.split('_')[1]}-{idx + 1:02d}"))

    brawl_guild = [
        "brawl_aggro", "brawl_aggro",
        "brawl_mid", "brawl_mid", "brawl_mid",
        "brawl_ramp", "brawl_ctrl", "brawl_ctrl",
    ]
    for cols in GUILDS:
        tag = "".join(cols).lower()
        for idx, a in enumerate(brawl_guild):
            eff = "brawl_mid" if (a == "brawl_ctrl" and "U" not in cols and "W" not in cols and "B" not in cols) else a
            plan.append((cols, eff, None, f"brawl-g-{tag}-{eff.split('_')[1]}-{idx + 1:02d}"))

    brawl_tri = ["brawl_aggro", "brawl_mid", "brawl_mid", "brawl_ramp", "brawl_ramp", "brawl_ctrl"]
    for cols in TRIS:
        tag = "".join(cols).lower()
        for idx, a in enumerate(brawl_tri):
            plan.append((cols, a, None, f"brawl-t-{tag}-{a.split('_')[1]}-{idx + 1:02d}"))

    assert len(plan) == 758, f"expected 758 base decks, got {len(plan)}"

    # === PART B: +442 Phase 8 Strategic Expansion (Big-Mana, Landfall, Reanimator, Vehicles, Dragons/Angels, Control) ===
    # 1. 90 Big-Mana Ramp Constructed decks
    ramp_specs = [
        (["G"], 12),
        (["R", "G"], 10),
        (["G", "W"], 10),
        (["G", "U"], 10),
        (["B", "G"], 8),
        (["R", "G", "W"], 7),
        (["G", "U", "R"], 7),
        (["G", "W", "U"], 6),
        (["B", "G", "U"], 6),
        (["B", "R", "G"], 6),
        (["W", "B", "G"], 4),
        (["R"], 2),
        (["B"], 2),
    ]
    for cols, cnt in ramp_specs:
        tag = "".join(cols).lower()
        for idx in range(cnt):
            plan.append((cols, "bigmana_ramp", None, f"p8-ramp-{tag}-{idx + 1:02d}"))

    # 2. 65 Landfall Synergy decks
    lf_specs = [
        (["G"], 10),
        (["R", "G"], 11),
        (["G", "W"], 9),
        (["G", "U"], 9),
        (["B", "G"], 6),
        (["R", "G", "W"], 6),
        (["G", "U", "R"], 6),
        (["G", "W", "U"], 4),
        (["B", "G", "U"], 4),
    ]
    for cols, cnt in lf_specs:
        tag = "".join(cols).lower()
        for idx in range(cnt):
            plan.append((cols, "landfall", None, f"p8-landfall-{tag}-{idx + 1:02d}"))

    # 3. 65 Reanimator Graveyard decks
    reanim_specs = [
        (["B"], 7),
        (["W", "B"], 9),
        (["B", "G"], 9),
        (["U", "B"], 7),
        (["B", "R"], 7),
        (["W", "B", "G"], 8),
        (["W", "U", "B"], 5),
        (["B", "G", "U"], 5),
        (["U", "B", "R"], 4),
        (["R", "W", "B"], 4),
    ]
    for cols, cnt in reanim_specs:
        tag = "".join(cols).lower()
        for idx in range(cnt):
            plan.append((cols, "reanimator", None, f"p8-reanim-{tag}-{idx + 1:02d}"))

    # 4. 60 Vehicles Crew/Midrange decks (including Greasefang-style WBG/WB/RW shells)
    veh_specs = [
        (["R", "W"], 8),
        (["W", "B"], 8),
        (["W", "B", "G"], 8),
        (["W", "U"], 6),
        (["G", "W"], 6),
        (["R", "G"], 6),
        (["B", "R"], 5),
        (["U", "R"], 5),
        (["R", "W", "B"], 4),
        (["U", "R", "W"], 4),
    ]
    for cols, cnt in veh_specs:
        tag = "".join(cols).lower()
        for idx in range(cnt):
            plan.append((cols, "vehicles", None, f"p8-vehicles-{tag}-{idx + 1:02d}"))

    # 5. 62 Dragons (32) + Angels Lifegain (30) Aerial Big-Mana decks
    dragon_specs = [
        (["R"], 5),
        (["R", "W"], 6),
        (["B", "R"], 5),
        (["R", "G"], 5),
        (["U", "R"], 3),
        (["B", "R", "G"], 3),
        (["R", "W", "B"], 3),
        (["G", "U", "R"], 2),
    ]
    for cols, cnt in dragon_specs:
        tag = "".join(cols).lower()
        for idx in range(cnt):
            plan.append((cols, "tribal_big", "Dragon", f"p8-dragons-{tag}-{idx + 1:02d}"))

    angel_specs = [
        (["W"], 6),
        (["G", "W"], 7),
        (["W", "B"], 6),
        (["R", "W"], 4),
        (["W", "B", "G"], 4),
        (["R", "G", "W"], 3),
    ]
    for cols, cnt in angel_specs:
        tag = "".join(cols).lower()
        for idx in range(cnt):
            plan.append((cols, "tribal_big", "Angel", f"p8-angels-{tag}-{idx + 1:02d}"))

    # 6. 60 Hard Control Draw-Go / Sweeper / PW decks
    ctrl_specs = [
        (["W", "U"], 10),
        (["U", "B"], 10),
        (["W", "U", "B"], 8),
        (["U", "R", "W"], 8),
        (["U", "B", "R"], 7),
        (["B", "G", "U"], 6),
        (["G", "W", "U"], 5),
        (["W", "B"], 3),
        (["U", "R"], 3),
    ]
    for cols, cnt in ctrl_specs:
        tag = "".join(cols).lower()
        for idx in range(cnt):
            plan.append((cols, "hard_control", None, f"p8-control-{tag}-{idx + 1:02d}"))

    # 7. 40 Brawl Big-Mana (20) + Limited Ramp (20) High-Variance Curve decks
    for idx, cols in enumerate(GUILDS + TRIS):
        tag = "".join(cols).lower()
        plan.append((cols, "brawl_bigmana", None, f"p8-brawl-bm-{tag}-{idx + 1:02d}"))
    for idx, cols in enumerate(GUILDS + TRIS):
        tag = "".join(cols).lower()
        plan.append((cols, "limited_ramp", None, f"p8-lim-ramp-{tag}-{idx + 1:02d}"))

    assert len(plan) == 1200, f"expected 1200 total decks, got {len(plan)}"
    return plan


def load_or_dump_catalog(root: Path, catalog_arg: str):
    if catalog_arg and os.path.exists(catalog_arg):
        return [json.loads(line) for line in open(catalog_arg, encoding="utf-8")]
    decktool = root / "rust/target/release/decktool"
    if not decktool.exists():
        raise FileNotFoundError(f"decktool binary not found at {decktool} and --catalog not provided")
    with tempfile.NamedTemporaryFile(suffix=".jsonl", delete=False) as tf:
        tmp_path = tf.name
    try:
        subprocess.run([str(decktool), "--dump-catalog", tmp_path], check=True)
        return [json.loads(line) for line in open(tmp_path, encoding="utf-8")]
    finally:
        if os.path.exists(tmp_path):
            os.remove(tmp_path)


def run_engine_verification(root: Path):
    decktool = root / "rust/target/release/decktool"
    archbench = root / "rust/target/release/archbench"
    suite_dir = root / "archbench/constructed-train-1200"

    if decktool.exists():
        t0 = time.time()
        proc = subprocess.run(
            [str(decktool), "--check-career", "--root", str(root)],
            capture_output=True,
            text=True,
            check=True,
        )
        miss_t1200 = []
        ok_t1200 = 0
        for line in proc.stdout.splitlines():
            if "Mage.Server/career-src/train-1200/" in line:
                if line.startswith("OK\t"):
                    ok_t1200 += 1
                else:
                    miss_t1200.append(line)
        print(
            f"DECKTOOL CHECK: train-1200 ok={ok_t1200}, missing={len(miss_t1200)} "
            f"({proc.stderr.strip()}) in {time.time() - t0:.2f}s",
            flush=True,
        )
        if miss_t1200 or ok_t1200 != 1200:
            raise RuntimeError(f"decktool --check-career failed on train-1200: ok={ok_t1200}, miss={miss_t1200[:5]}")

    if archbench.exists():
        # Verify the newly added Phase 8 archetypes specifically (indices >= 758) plus prefix deals
        t1 = time.time()
        p_s6 = subprocess.run(
            [
                str(archbench),
                "--suite", str(suite_dir),
                "--entrants", "host@s6,rust-quick",
                "--deals", "16",
                "--jobs", "8",
            ],
            capture_output=True,
            text=True,
            check=True,
        )
        dt_s6 = time.time() - t1
        failed_s6 = [ln for ln in p_s6.stdout.splitlines() if ": failed" in ln or "DECKS CHANGED" in ln]
        print(f"ARCHBENCH host@s6 vs rust-quick (16 deals / 32 games, {dt_s6:.2f}s):\n{p_s6.stdout.strip()}", flush=True)
        if failed_s6:
            raise RuntimeError(f"archbench host@s6 smoke failed: {failed_s6[:5]}")

        t2 = time.time()
        p_wide = subprocess.run(
            [
                str(archbench),
                "--suite", str(suite_dir),
                "--entrants", "rust-quick,random",
                "--deals", "1200",
                "--jobs", "8",
            ],
            capture_output=True,
            text=True,
            check=True,
        )
        dt_wide = time.time() - t2
        failed_wide = [ln for ln in p_wide.stdout.splitlines() if ": failed" in ln or "DECKS CHANGED" in ln]
        print(
            f"ARCHBENCH rust-quick vs random across ALL 1200 decks (1200 deals / 2400 games, {dt_wide:.2f}s):\n{p_wide.stdout.strip()}",
            flush=True,
        )
        if failed_wide:
            raise RuntimeError(f"archbench 1200-deal sweep failed: {failed_wide[:5]}")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--root", default=str(Path(__file__).resolve().parents[2]))
    ap.add_argument("--catalog", default="")
    ap.add_argument("--seed", type=int, default=202608)
    ap.add_argument("--skip-engine-check", action="store_true")
    args = ap.parse_args()

    root = Path(args.root).resolve()
    rng = random.Random(args.seed)

    # 1. Load held-out OOD suite: enforce 0% deck AND 0% non-basic card overlap across ALL 1,200 decks
    ood_suite = json.loads((root / "archbench/constructed-ood-1/suite.json").read_text(encoding="utf-8"))
    ood_files = {d["file"] for d in ood_suite["decks"]}
    ood_hashes = {d["fnv64"] for d in ood_suite["decks"]}
    ood_bags = []
    ood_nonbasic_cards = set()
    for d in ood_suite["decks"]:
        bag = parse_deck_cards((root / d["file"]).read_text(encoding="utf-8", errors="replace"))
        ood_bags.append(bag)
        ood_nonbasic_cards.update(k for k in bag if k not in ALL_BASIC_NAMES)

    # 2. Load constructed-2 suite: enforce 0% deck overlap (both file paths and fnv64 hashes)
    c2_suite = json.loads((root / "archbench/constructed-2/suite.json").read_text(encoding="utf-8"))
    c2_files = {d["file"] for d in c2_suite["decks"]}
    c2_hashes = {d["fnv64"] for d in c2_suite["decks"]}

    # 3. Load frozen 16,483 verified card registry + views.json.gz + CardDb catalog
    reg_path = root / "rust/crates/playmat-ai/src/card_registry_32k.txt"
    verified_set = {ln.strip() for ln in reg_path.read_text(encoding="utf-8").splitlines() if ln.strip()}
    with gzip.open(root / "rust/crates/playmat-engine/cards/views.json.gz", "rt", encoding="utf-8") as f:
        raw_views = json.load(f)

    raw_catalog = load_or_dump_catalog(root, args.catalog)
    dual_lands = []
    fetch_lands = []
    roles = defaultdict(list)
    by_name = {}

    for raw_c in raw_catalog:
        nm = raw_c["name"]
        if nm in ALL_BASIC_NAMES:
            by_name[nm] = {**raw_c, "enters_tapped": False, "is_basic_fetch": False, "dead": False}
            continue
        if nm not in verified_set or nm in ood_nonbasic_cards or "//" in nm:
            continue
        c = enrich_card(raw_c, raw_views.get(nm))
        if c.get("dead"):
            continue
        by_name[nm] = c
        if c["is_land"]:
            if not c["is_basic"]:
                if c.get("is_basic_fetch"):
                    fetch_lands.append(c)
                elif len(c["land_colors"]) >= 2:
                    dual_lands.append(c)
            continue
        roles["any_spell"].append(c)
        if c["is_creature"]:
            if c["mv"] <= 2 and (c["power"] >= 1 or c["is_ramp"] or c["is_landfall"]):
                roles["c_lo"].append(c)
            elif 3 <= c["mv"] <= 4 and (c["power"] >= 2 or c["is_ramp"] or c["is_landfall"]):
                roles["c_mid"].append(c)
            elif 5 <= c["mv"] <= 7 and c["power"] >= 3:
                roles["c_hi"].append(c)
            if 6 <= c["mv"] <= 8 and c["power"] >= 5:
                roles["c_bomb"].append(c)
        if c["is_vehicle"]:
            roles["vehicle"].append(c)
        if c["is_landfall"]:
            roles["landfall"].append(c)
        if c["is_reanim"]:
            roles["reanim"].append(c)
        if c["is_gy_enabler"]:
            roles["gy_enabler"].append(c)
        if c["is_removal"] and not c["sweeper"]:
            roles["removal"].append(c)
        if c["sweeper"]:
            roles["sweeper"].append(c)
        if c["is_burn"]:
            roles["burn"].append(c)
        if c["counter"]:
            roles["counter"].append(c)
        if c["pump"] and not c["is_removal"]:
            roles["pump"].append(c)
        if c["is_draw"]:
            roles["draw"].append(c)
        if c["is_ramp"]:
            roles["ramp"].append(c)

    roles["_by_name"] = by_name
    print(
        "CATALOG POOLS (verified & strictly OOD-disjoint):",
        {k: len(v) for k, v in sorted(roles.items()) if k != "_by_name"},
        f"duals={len(dual_lands)} fetches={len(fetch_lands)}",
        flush=True,
    )

    plan = build_deck_plan()
    out_dir = root / "Mage.Server/career-src/train-1200"
    out_dir.mkdir(parents=True, exist_ok=True)
    for old in out_dir.glob("*.txt"):
        old.unlink()

    used_counts = Counter()
    all_decks = []
    seen_hashes = set(ood_hashes) | set(c2_hashes)
    max_ood_jacc = 0.0
    suite_cards = set()
    gate_rejects = Counter()

    for idx_d, (cols, arch, tribe, slug) in enumerate(plan):
        built = False
        for attempt in range(80):
            picked, lands = build_deck(rng, cols, arch, roles, dual_lands, fetch_lands, used_counts, focus_tribe=tribe)
            ok, reason = simulate_coherence_gate(
                args.seed * 10000 + idx_d * 100 + attempt, arch, cols, picked, lands, by_name
            )
            if not ok:
                gate_rejects[reason.split("=")[0]] += 1
                continue
            bag = Counter(picked) + Counter(lands)
            leaked = (set(bag.keys()) - ALL_BASIC_NAMES) & ood_nonbasic_cards
            if leaked:
                raise AssertionError(f"OOD card leaked into {slug}: {leaked}")
            mj = max((jaccard_nonbasic(bag, ob) for ob in ood_bags), default=0.0)
            lines = [
                f"# name: Train1200 {slug}",
                f"# archetype: {arch}" + (f" ({tribe})" if tribe else ""),
                f"# colors: {''.join(cols)}",
                "# source: synthetic-train-1200 (strictly OOD-card-disjoint & C2-deck-disjoint, Karsten manabase)",
            ]
            for nm, cnt in sorted(picked.items()):
                lines.append(f"{cnt} {nm}")
            for nm, cnt in sorted(lands.items()):
                lines.append(f"{cnt} {nm}")
            text = "\n".join(lines) + "\n"
            h = fnv64(text)
            if h not in seen_hashes and mj == 0.0:
                seen_hashes.add(h)
                max_ood_jacc = max(max_ood_jacc, mj)
                for nm in picked:
                    used_counts[nm] += 1
                for nm in lands:
                    if nm not in ALL_BASIC_NAMES:
                        used_counts[nm] += 1
                suite_cards.update(picked.keys())
                suite_cards.update(lands.keys())
                rel = f"Mage.Server/career-src/train-1200/{slug}.txt"
                (root / rel).write_text(text, encoding="utf-8")
                all_decks.append({"file": rel, "fnv64": h})
                built = True
                break
        if not built:
            raise RuntimeError(f"Failed quality gate after 80 attempts for {slug} ({cols}, {arch}, {tribe})")

    # Hard audit assertions: 0 OOD deck overlap, 0 C2 deck overlap, 0 OOD non-basic card overlap!
    assert len(all_decks) == 1200, f"expected 1200 decks, got {len(all_decks)}"
    for d in all_decks:
        assert d["file"] not in ood_files, f"OOD filename leak: {d['file']}"
        assert d["fnv64"] not in ood_hashes, f"OOD hash leak: {d['fnv64']}"
        assert d["file"] not in c2_files, f"C2 filename leak: {d['file']}"
        assert d["fnv64"] not in c2_hashes, f"C2 hash leak: {d['fnv64']}"

    ood_card_overlap = (suite_cards - ALL_BASIC_NAMES) & ood_nonbasic_cards
    assert len(ood_card_overlap) == 0, f"OOD non-basic card leak: {ood_card_overlap}"
    assert max_ood_jacc == 0.0, f"expected max_ood_jacc == 0.0, got {max_ood_jacc}"
    distinct_verified = len(suite_cards & verified_set)
    assert distinct_verified >= 8500, f"expected >= 8500 distinct verified cards, got {distinct_verified}"

    suite_dir = root / "archbench/constructed-train-1200"
    suite_dir.mkdir(parents=True, exist_ok=True)
    n = len(all_decks)
    suite = {
        "suite": "constructed-train@1200",
        "created": "2026-11-30",
        "about": (
            f"Phase 8 quality-gated training deck pool: {n} Karsten-manabase 60-card Constructed, "
            f"Big-Mana/Ramp, Landfall, Reanimator, Vehicles, Dragons/Angels, Control, Tribal, Limited-curve, "
            f"and Brawl/Singleton decks ({distinct_verified} distinct verified cards; 0 OOD deck overlap, "
            f"0 OOD non-basic card overlap, 0 constructed-2 deck overlap, max OOD Jaccard 0.000)."
        ),
        "deals": n * (n - 1),
        "turn_cap": 30,
        "duplicate": True,
        "anchor": {"random": 1000},
        "decks": all_decks,
        "mulligans": True,
    }
    suite_path = suite_dir / "suite.json"
    suite_path.write_text(json.dumps(suite, indent=2) + "\n", encoding="utf-8")

    print(
        f"BUILT constructed-train-1200: total={n} decks, distinct_verified_cards={distinct_verified}, "
        f"ood_nonbasic_overlap={len(ood_card_overlap)}, c2_deck_overlap=0, max_ood_jaccard={max_ood_jacc:.4f}, "
        f"mulligans={suite['mulligans']}, gate_rejects_resampled={dict(gate_rejects)}",
        flush=True,
    )

    if not args.skip_engine_check:
        run_engine_verification(root)


if __name__ == "__main__":
    main()
