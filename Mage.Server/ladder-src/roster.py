#!/usr/bin/env python3
"""Canonical Rust-served ladder roster, decoupled pilots, and flex-slot packages generator.

    python3 Mage.Server/ladder-src/roster.py

Reads:
  - data/ladder/decks/<format>/*.dck (all 7 formats)
  - data/ladder/brews/<format>/*.dck (procedural FNM brews, tier="brew")
  - data/ladder/playbooks.json
  - data/career/cosmetics.json
  - Mage.Server/src/main/resources/ladder/bots.json (previous calibrated ratings seed)
  - rust/crates/playmat-engine/cards/{views.json.gz, verified.txt}
  - data/formats/*.toml, data/boosters/*.toml, Mage.Sets/src/mage/sets/*.java

Writes:
  - data/ladder/bots.json (version 3, all 7 formats, true WUBRG colors, Jaccard families,
    Gen 3 fair hidden-information AI pins, Modern League + budget bots, procedural brews)
  - data/ladder/pilots.json (version 1, decoupled personas with color-matched cosmetics)
  - data/ladder/flex.json (version 1, curated format-legal verified flex-slot swap packages)
"""
import gzip
import hashlib
import json
import os
import re
import sys
from collections import Counter, defaultdict

HERE = os.path.dirname(os.path.abspath(__file__))
SERVER = os.path.dirname(HERE)
REPO = os.path.dirname(SERVER)

# Reuse exact format legality & deck parsing helpers from build_decks.py
sys.path.insert(0, HERE)
import build_decks as bd

LADDER_DIR = os.path.join(REPO, "data", "ladder")
LADDER_DECKS = os.path.join(LADDER_DIR, "decks")
LADDER_BREWS = os.path.join(LADDER_DIR, "brews")
PLAYBOOKS_PATH = os.path.join(LADDER_DIR, "playbooks.json")
COSMETICS_PATH = os.path.join(REPO, "data", "career", "cosmetics.json")
PREV_BOTS_PATH = os.path.join(SERVER, "src", "main", "resources", "ladder", "bots.json")
VIEWS_PATH = os.path.join(REPO, "rust", "crates", "playmat-engine", "cards", "views.json.gz")
VERIFIED_PATH = os.path.join(REPO, "rust", "crates", "playmat-engine", "cards", "verified.txt")

OUT_BOTS = os.path.join(LADDER_DIR, "bots.json")
OUT_PILOTS = os.path.join(LADDER_DIR, "pilots.json")
OUT_FLEX = os.path.join(LADDER_DIR, "flex.json")

FORMATS = ["standard", "pioneer", "modern", "pauper", "commander", "brawl", "legacy"]
CONSTRUCTED_FORMATS = {"standard", "pioneer", "modern", "pauper", "legacy"}
PRIORITY_FORMATS = ["standard", "modern", "pioneer", "pauper", "commander"]

SKILLS = {1: "quick", 3: "light", 5: "half", 7: "full", 8: "mythic"}

# Skill bands by deck kind
BANDS = {
    "starter": [1, 3, 5],
    "signature": [1, 3, 5],
    "act1": [1, 3, 5],
    "act2": [3, 5, 7],
    "act3": [5, 7],
    "opp": [3, 5],
    "meta": [5, 7],
    "budget": [5, 7],
    "rogue": [5],
    "tier2": [5, 7],
    "tier1": [7],
}

# Fair hidden-information Rust AI pins (Gen 3 Diamond s7 + Gen 4 Mythic Boss s8):
# - skill 1-3: hide=1+samples=2+mulligan_net=1
# - skill 5:   hide=1+samples=4+mulligan_net=1+plans=1
# - skill 7:   Diamond net=mythic Gumbel multi-tree ISMCTS (iters=48, time_ms=450)
# - skill 8:   Mythic Boss net=mythic Gumbel multi-tree ISMCTS (iters=96, time_ms=800)
AI_PINS = {
    1: "budget=400+width=3+extra_turns=0+playout_cap=800+policy=playouts+hide=1+samples=2+mulligan_net=1+playout=1+eval=1+plans=0+mulligan_sim=0+blunder=160+net=builtin+temp=0+eta=10000+rollout=-+consider=4+cpuct=300+iters=128",
    3: "budget=1200+width=5+extra_turns=0+playout_cap=1500+policy=playouts+hide=1+samples=2+mulligan_net=1+playout=2+eval=1+plans=0+mulligan_sim=0+blunder=100+net=builtin+temp=0+eta=10000+rollout=-+consider=4+cpuct=300+iters=256",
    5: "budget=4500+width=10+extra_turns=1+playout_cap=1500+policy=playouts+hide=1+samples=4+mulligan_net=1+plans=1+playout=2+eval=2+mulligan_sim=0+blunder=10+net=builtin+temp=0+eta=10000+rollout=-+consider=4+cpuct=300+iters=256",
    7: "policy=ismcts+net=mythic+hide=1+samples=4+mulligan_net=1+belief_pass=1+belief_ms=1+gumbel_root=1+multi_tree=1+solver=1+fpu_vnode=1+cpuct_dyn=1+act_q_fpu=1+leaf_blend=1000+iters=48+time_ms=450+width=14+budget=8000",
    8: "policy=ismcts+net=mythic+hide=1+samples=4+mulligan_net=1+belief_pass=1+belief_ms=1+gumbel_root=1+multi_tree=1+solver=1+fpu_vnode=1+cpuct_dyn=1+act_q_fpu=1+leaf_blend=1000+iters=96+time_ms=800+width=16+budget=10000",
}

PRIOR_DECK = {
    "starter": 0, "signature": 20, "act1": 60, "opp": 110, "brew": 100,
    "act2": 160, "rogue": 190, "budget": 210, "act3": 250, "tier2": 270,
    "meta": 310, "tier1": 350,
}
PRIOR_SKILL = {1: 0, 3: 140, 5: 250, 7: 370, 8: 420}
MYTHIC_BOSSES_PER_FORMAT = 18

BASICS = {
    "Plains": "W", "Island": "U", "Swamp": "B", "Mountain": "R", "Forest": "G",
    "Snow-Covered Plains": "W", "Snow-Covered Island": "U", "Snow-Covered Swamp": "B",
    "Snow-Covered Mountain": "R", "Snow-Covered Forest": "G",
}
ALL_BASICS = set(BASICS.keys()) | {"Wastes", "Snow-Covered Wastes"}
COLOR_MAP = {"white": "W", "blue": "U", "black": "B", "red": "R", "green": "G"}

GIVEN = [
    "Vessa", "Brann", "Oriel", "Tamsin", "Corwin", "Ilse", "Maren", "Dorian", "Selka", "Hollis", "Ysolde", "Fenwick",
    "Aldra", "Caspian", "Neve", "Rook", "Liora", "Thane", "Mirela", "Osric", "Wynn", "Kesta", "Garrick", "Petra",
    "Soren", "Elodie", "Bastian", "Rhea", "Lucan", "Sabine", "Torvald", "Inka", "Emrys", "Junia", "Kael", "Nadira",
    "Perrin", "Odile", "Hask", "Zara", "Calder", "Brielle", "Ansel", "Mireille", "Tobiah", "Fiora", "Edric", "Lark",
    "Quill", "Saoirse", "Varo", "Delphine", "Roan", "Talia", "Ivo", "Marisol", "Cato", "Wren", "Ezra", "Lysandra",
]
FAMILY_NAMES = [
    "Quillmoor", "Ashgrove", "Vantreth", "Coldwater", "Ember", "Halloway", "Stormcall", "Duskmere", "Brightwell",
    "Thornfield", "Ravensmark", "Ironvale", "Saltmarsh", "Greaves", "Marrowind", "Fairhollow", "Blackwood", "Kestrel",
    "Oakhart", "Mistral", "Copperfield", "Wyndham", "Starling", "Holloway", "Redcliff", "Frostmere", "Larkspur",
    "Penhallow", "Grimsby", "Silverthorn",
]

# Color-coordinated cosmetic pools (all verified IDs from data/career/cosmetics.json)
COLOR_COSMETICS = {
    "W": {
        "avatar": ["lion", "angel", "pegasus", "griffin", "unicorn", "sun-paladin", "eagle", "cat", "hound"],
        "sleeve": ["gold", "silver", "bone", "scene-sun-moon", "scene-banner", "guild-azorius", "celestial-astrolabe"],
        "playmat": ["sand", "aurora", "starlit-orrery"],
        "frame": ["frame-gold", "frame-sun", "frame-crown", "frame-laurel", "frame-filigree"],
        "title": ["lightbringer", "oathkeeper", "banisher", "high-priest", "lifebinder", "vanguard", "bulwark", "w-champion", "questing-knight"],
    },
    "U": {
        "avatar": ["owl", "drake", "sphinx", "octopus", "kraken", "heron", "otter", "djinn", "serpent"],
        "sleeve": ["indigo", "storm", "foil", "scene-stormsea", "scene-archive", "scene-book-tower", "guild-azorius", "guild-izzet"],
        "playmat": ["slate", "indigo", "frost", "sunken-reef", "starlit-orrery"],
        "frame": ["frame-tide", "frame-frost", "frame-astral", "frame-star", "frame-silver", "frame-rune"],
        "title": ["tidecaller", "archmage", "scholar", "archivist", "denier", "spellslinger", "mindbreaker", "millwright", "u-champion", "tactician"],
    },
    "B": {
        "avatar": ["raven", "bat", "bog-witch", "basilisk", "wyvern", "wolf", "cat", "serpent"],
        "sleeve": ["obsidian", "ink", "ash", "wine", "bone", "scene-vault", "guild-rakdos", "guild-golgari"],
        "playmat": ["midnight", "obsidian-forge", "velvet-command"],
        "frame": ["frame-chain", "frame-thorn", "frame-rune", "frame-bronze", "frame-filigree"],
        "title": ["gravecaller", "necromancer", "reaper", "kingslayer", "b-champion", "rival", "closer", "enchanter"],
    },
    "R": {
        "avatar": ["phoenix", "fox", "manticore", "minotaur", "tiger", "boar", "ram", "chimera", "wyvern"],
        "sleeve": ["ember", "rust", "copper", "dragon-scales", "scene-anvil", "scene-war-table", "scene-arena", "guild-rakdos", "guild-izzet"],
        "playmat": ["rose", "amber", "obsidian-forge", "tavern-oak"],
        "frame": ["frame-ember", "frame-molten", "frame-storm", "frame-bronze", "frame-mythic"],
        "title": ["firebrand", "blitz", "warlord", "devastator", "r-champion", "machine-breaker", "contender", "sparring-partner"],
    },
    "G": {
        "avatar": ["stag", "treant", "hydra", "wolf", "badger", "tortoise", "frog", "hare", "bull", "boar"],
        "sleeve": ["jade", "pine", "clay", "scene-trail", "scene-mana-well", "scene-summit", "guild-golgari"],
        "playmat": ["jade", "lotus-pond", "tavern-oak", "sand"],
        "frame": ["frame-grove", "frame-verdigris", "frame-thorn", "frame-laurel", "frame-bronze"],
        "title": ["wildspeaker", "beastmaster", "cultivator", "pathfinder", "swarmlord", "g-champion", "summit", "lifebinder"],
    },
    "C": {
        "avatar": ["golem", "automaton", "eldrazi-seer", "chimera"],
        "sleeve": ["silver", "foil", "scene-clockwork", "scene-hourglass", "celestial-astrolabe"],
        "playmat": ["slate", "starlit-orrery", "midnight"],
        "frame": ["frame-silver", "frame-astral", "frame-rune", "frame-filigree"],
        "title": ["grand-artificer", "armorer", "colorless-champion", "artisan", "timeless"],
    },
}

EMOTE_BY_ARCH = {
    "control": "stoic",
    "combo": "stoic",
    "graveyard": "stoic",
    "tempo": "competitive",
    "midrange": "competitive",
    "burn": "competitive",
    "aggro": "playful",
    "sacrifice": "playful",
    "tribal": "friendly",
    "ramp": "friendly",
}


def h(text):
    return int(hashlib.sha256(text.encode("utf-8")).hexdigest(), 16)


def kind_of(stem):
    for k in ("starter", "signature", "meta", "budget", "act1", "act2", "act3", "tier1", "tier2", "rogue", "opp", "brew"):
        if stem.startswith(k):
            return k
    return None


def tier_of(kind):
    if kind in ("tier1", "meta", "act3"):
        return "meta"
    if kind in ("tier2", "act2"):
        return "tier2"
    if kind == "rogue":
        return "rogue"
    if kind == "budget":
        return "budget"
    if kind == "brew":
        return "brew"
    return "starter"


def infer_archetype(stem, name):
    text = f"{stem} {name}".lower()
    if "burn" in text or "sligh" in text or "madness" in text:
        return "burn"
    if "control" in text or "miracles" in text or "tron" in text or "garden" in text or "talrand" in text:
        return "control"
    if "sacrifice" in text or "aristocrat" in text or "gisa" in text or "judith" in text or "korvold" in text or "sephiroth" in text:
        return "sacrifice"
    if any(k in text for k in ("reanimat", "goryo", "grave", "phoenix", "greasefang", "dredge")):
        return "graveyard"
    if any(k in text for k in ("combo", "storm", "mill", "rhinos", "living-end", "walls", "sneak-show", "depths", "kinnan", "familiars")):
        return "combo"
    if any(k in text for k in ("ramp", "landfall", "devotion", "domain", "eldrazi", "tatyova", "ghalta", "dinosaurs", "roxanne", "urzatron")):
        return "ramp"
    if any(k in text for k in ("tempo", "prowess", "spirits", "skies", "merfolk", "rogue", "spellementals", "flash", "enchantments", "terror", "delver", "faeries", "balmor", "yuriko", "kykar", "flyers")):
        return "tempo"
    if any(k in text for k in ("aggro", "weenie", "mono-red", "red line", "red deck wins", "zoo", "lizards", "auras", "heroic", "convoke", "ensoul", "bogles", "stompy", "affinity", "infect", "sram", "rafiq", "voltron", "anim-pakal", "arabella", "krenko", "goblins")):
        return "aggro"
    if any(k in text for k in ("humans", "vampires", "angels", "dragons", "elves", "lifegain", "taxes", "squirrels", "rats", "zombies", "slivers", "bears", "ayula", "soul-sisters", "hare-apparent", "edgar", "lathril", "giada", "hakbal", "pantlaza", "ur-dragon", "arahbo")):
        return "tribal"
    return "midrange"


def true_deck_colors(fmt, main_e, sb_e, views):
    """Computes exact WUBRG colors from card data (views.json color, mana cost pips, basics, and commander color identity)."""
    found = set()
    # For Commander/Brawl, commander color identity is authoritative (union with maindeck spells)
    entries = main_e + (sb_e if fmt in ("commander", "brawl") else [])
    for _, _, card in entries:
        if card in BASICS:
            found.add(BASICS[card])
        v = views.get(card)
        if not v:
            continue
        col = v.get("color") or {}
        for k, letter in COLOR_MAP.items():
            if col.get(k):
                found.add(letter)
        cost_str = "".join(v.get("manaCostLeftStr") or [])
        for sym in re.findall(r"\{([WUBRG])\}", cost_str):
            found.add(sym)
        if fmt in ("commander", "brawl") and card in {c for _, _, c in sb_e}:
            ci = v.get("originalColorIdentity")
            if isinstance(ci, dict):
                for k, letter in COLOR_MAP.items():
                    if ci.get(k):
                        found.add(letter)
            elif isinstance(ci, list):
                for sym in ci:
                    if sym in "WUBRG":
                        found.add(sym)
    return "".join(c for c in "WUBRG" if c in found)


def compute_families(deck_records):
    """Union-find Jaccard clustering (>= 0.38 non-basic overlap) per format."""
    by_fmt = defaultdict(list)
    for rec in deck_records:
        by_fmt[rec["format"]].append(rec)

    families = {}
    for fmt, recs in by_fmt.items():
        n = len(recs)
        parent = list(range(n))

        def find(x):
            while parent[x] != x:
                parent[x] = parent[parent[x]]
                x = parent[x]
            return x

        def union(a, b):
            ra, rb = find(a), find(b)
            if ra != rb:
                if ra < rb:
                    parent[rb] = ra
                else:
                    parent[ra] = rb

        nb_sets = [r["nonbasics"] for r in recs]
        for i in range(n):
            ai = nb_sets[i]
            if not ai:
                continue
            for j in range(i + 1, n):
                aj = nb_sets[j]
                if not aj:
                    continue
                inter = len(ai & aj)
                if inter == 0:
                    continue
                jacc = inter / len(ai | aj)
                if jacc >= 0.38:
                    union(i, j)

        root_to_id = {}
        cluster_idx = 1
        for i, rec in enumerate(recs):
            r = find(i)
            if r not in root_to_id:
                root_to_id[r] = f"{fmt}-f{cluster_idx:02d}"
                cluster_idx += 1
            families[rec["deck"]] = root_to_id[r]
    return families


def pick_color_cosmetic(colors, kind, seed, valid_ids):
    primary = colors[0] if colors else "C"
    pool = []
    for c in (colors or "C"):
        for cid in COLOR_COSMETICS.get(c, COLOR_COSMETICS["C"])[kind]:
            if cid in valid_ids and cid not in pool:
                pool.append(cid)
    if not pool:
        pool = [cid for cid in COLOR_COSMETICS.get(primary, COLOR_COSMETICS["C"])[kind] if cid in valid_ids]
    if not pool:
        pool = sorted(valid_ids)
    return pool[h(f"{seed}:{kind}") % len(pool)]


def build_pilots(bots, valid_cosmetics):
    """Generates 56 decoupled recurring ladder pilots with color-matched cosmetics and 3-5 compatible decks."""
    # Group distinct non-brew decks by deck ref
    deck_info = {}
    for b in bots:
        if b["tier"] == "brew":
            continue
        ref = b["deck"]
        if ref not in deck_info:
            deck_info[ref] = {
                "deck": ref,
                "format": b["format"],
                "colors": b["colors"],
                "archetype": b["archetype"],
                "tier": b["tier"],
                "maxSkill": b["skill"],
                "minSkill": b["skill"],
            }
        else:
            deck_info[ref]["maxSkill"] = max(deck_info[ref]["maxSkill"], b["skill"])
            deck_info[ref]["minSkill"] = min(deck_info[ref]["minSkill"], b["skill"])

    all_decks = sorted(deck_info.values(), key=lambda d: (d["format"], d["deck"]))

    # 56 diverse pilot archetypes spanning all mono, guild, shard/wedge, and colorless identities
    PILOT_SPECS = [
        # Mono-color specialists (15)
        ("W", ["aggro", "tribal"], ["standard", "pioneer", "modern", "pauper"], [1, 5]),
        ("W", ["control", "midrange"], ["standard", "pioneer", "modern", "commander"], [5, 7]),
        ("W", ["aggro", "tribal"], ["pioneer", "modern", "pauper", "commander"], [3, 7]),
        ("U", ["tempo", "control"], ["standard", "pioneer", "modern", "pauper"], [5, 7]),
        ("U", ["tempo", "tribal"], ["standard", "modern", "pauper", "legacy"], [3, 7]),
        ("U", ["control", "combo"], ["pioneer", "modern", "commander", "legacy"], [5, 7]),
        ("B", ["midrange", "sacrifice"], ["standard", "pioneer", "modern", "pauper"], [3, 7]),
        ("B", ["graveyard", "midrange"], ["standard", "pioneer", "modern", "commander"], [5, 7]),
        ("B", ["control", "tribal"], ["standard", "pauper", "commander", "legacy"], [1, 5]),
        ("R", ["burn", "aggro"], ["standard", "pioneer", "modern", "pauper"], [1, 5]),
        ("R", ["burn", "tempo"], ["standard", "modern", "pauper", "legacy"], [5, 7]),
        ("R", ["aggro", "tribal"], ["standard", "pioneer", "modern", "commander"], [3, 7]),
        ("G", ["ramp", "tribal"], ["standard", "pioneer", "modern", "commander"], [3, 7]),
        ("G", ["aggro", "midrange"], ["standard", "pioneer", "pauper", "brawl"], [1, 5]),
        ("G", ["ramp", "midrange"], ["pioneer", "modern", "commander", "brawl"], [5, 7]),
        # Guild specialists (30: 3 per guild)
        ("WU", ["control", "tempo"], ["standard", "pioneer", "modern", "legacy"], [5, 7]),
        ("WU", ["tempo", "aggro"], ["standard", "pioneer", "modern", "pauper"], [3, 7]),
        ("WU", ["control", "combo"], ["standard", "pioneer", "pauper", "commander"], [1, 5]),
        ("UB", ["tempo", "control"], ["standard", "pioneer", "modern", "legacy"], [5, 7]),
        ("UB", ["graveyard", "combo"], ["standard", "pioneer", "modern", "commander"], [5, 7]),
        ("UB", ["tempo", "midrange"], ["standard", "pauper", "commander", "legacy"], [3, 7]),
        ("BR", ["midrange", "sacrifice"], ["standard", "pioneer", "modern", "commander"], [5, 7]),
        ("BR", ["aggro", "burn"], ["standard", "pioneer", "pauper", "brawl"], [1, 5]),
        ("BR", ["sacrifice", "graveyard"], ["pioneer", "modern", "commander", "brawl"], [3, 7]),
        ("RG", ["aggro", "midrange"], ["standard", "pioneer", "modern", "brawl"], [3, 7]),
        ("RG", ["ramp", "midrange"], ["standard", "pioneer", "commander", "brawl"], [5, 7]),
        ("RG", ["aggro", "burn"], ["standard", "modern", "pauper", "legacy"], [1, 5]),
        ("GW", ["tribal", "midrange"], ["standard", "pioneer", "modern", "commander"], [5, 7]),
        ("GW", ["aggro", "tribal"], ["standard", "pioneer", "modern", "pauper"], [3, 7]),
        ("GW", ["midrange", "ramp"], ["pioneer", "modern", "commander", "brawl"], [1, 5]),
        ("WB", ["control", "midrange"], ["standard", "pioneer", "modern", "legacy"], [5, 7]),
        ("WB", ["tribal", "sacrifice"], ["standard", "pioneer", "commander", "brawl"], [3, 7]),
        ("WB", ["midrange", "control"], ["standard", "pauper", "legacy", "commander"], [1, 5]),
        ("UR", ["tempo", "burn"], ["standard", "pioneer", "modern", "legacy"], [5, 7]),
        ("UR", ["graveyard", "combo"], ["pioneer", "modern", "commander", "brawl"], [5, 7]),
        ("UR", ["tempo", "aggro"], ["standard", "pioneer", "pauper", "commander"], [3, 7]),
        ("BG", ["midrange", "graveyard"], ["standard", "pioneer", "modern", "pauper"], [5, 7]),
        ("BG", ["tribal", "sacrifice"], ["standard", "modern", "commander", "brawl"], [3, 7]),
        ("BG", ["midrange", "control"], ["pioneer", "pauper", "commander", "legacy"], [1, 5]),
        ("RW", ["aggro", "burn"], ["standard", "pioneer", "modern", "legacy"], [5, 7]),
        ("RW", ["aggro", "tribal"], ["standard", "pioneer", "commander", "brawl"], [3, 7]),
        ("RW", ["burn", "midrange"], ["standard", "modern", "pauper", "brawl"], [1, 5]),
        ("GU", ["tempo", "ramp"], ["standard", "pioneer", "commander", "brawl"], [5, 7]),
        ("GU", ["ramp", "combo"], ["standard", "pauper", "commander", "brawl"], [3, 7]),
        ("GU", ["tempo", "tribal"], ["pioneer", "modern", "commander", "legacy"], [1, 5]),
        # Tri-color & Colorless specialists (11)
        ("WUB", ["control", "tempo"], ["standard", "modern", "commander", "legacy"], [5, 7]),
        ("URW", ["control", "aggro"], ["standard", "pioneer", "modern", "brawl"], [5, 7]),
        ("BRG", ["midrange", "sacrifice"], ["pioneer", "modern", "commander", "legacy"], [5, 7]),
        ("WBG", ["midrange", "graveyard"], ["pioneer", "modern", "commander"], [3, 7]),
        ("GWU", ["tempo", "aggro"], ["modern", "commander", "legacy"], [5, 7]),
        ("RWB", ["midrange", "aggro"], ["modern", "commander", "brawl"], [5, 7]),
        ("UBR", ["midrange", "control"], ["pauper", "modern", "commander"], [5, 7]),
        ("RGW", ["ramp", "aggro"], ["standard", "modern", "commander", "brawl"], [3, 7]),
        ("BGU", ["ramp", "midrange"], ["pioneer", "commander", "legacy"], [5, 7]),
        ("GUR", ["combo", "ramp"], ["modern", "commander", "brawl"], [5, 7]),
        ("C", ["ramp", "aggro"], ["modern", "pauper", "legacy"], [5, 7]),
    ]

    used_names = set()
    used_deck_counts = Counter()
    pilots = []

    for idx, (col_str, archs, fmts, skill_band) in enumerate(PILOT_SPECS):
        pid = f"pilot-{idx + 1:03d}"
        # Deterministic unique name
        seed_int = h(f"pilot-name-v1:{pid}:{col_str}")
        pname = None
        for k in range(len(GIVEN) * len(FAMILY_NAMES)):
            cand = GIVEN[(seed_int + k) % len(GIVEN)] + " " + FAMILY_NAMES[(seed_int // len(GIVEN) + k * 7) % len(FAMILY_NAMES)]
            if cand not in used_names:
                used_names.add(cand)
                pname = cand
                break
        assert pname

        # Select 3-5 compatible decks (preferring exact color/subset match + archetype affinity + balanced coverage)
        pcols = set(col_str) if col_str != "C" else set()
        scored = []
        for d in all_decks:
            if d["format"] not in fmts:
                continue
            dcols = set(d["colors"])
            if col_str == "C":
                col_score = 3 if not dcols else (1 if len(dcols) <= 1 else -5)
            else:
                if dcols == pcols:
                    col_score = 4
                elif dcols and dcols.issubset(pcols):
                    col_score = 3
                elif pcols and pcols.issubset(dcols):
                    col_score = 2
                elif len(dcols & pcols) >= 1:
                    col_score = 1
                else:
                    col_score = -4
            if col_score < 1:
                continue
            arch_score = 3 if d["archetype"] in archs else 0
            skill_overlap = 1 if not (d["maxSkill"] < skill_band[0] or d["minSkill"] > skill_band[1]) else 0
            total = col_score * 2 + arch_score + skill_overlap - used_deck_counts[d["deck"]] * 1.5
            scored.append((total, h(f"{pid}:{d['deck']}") % 100, d["deck"]))
        scored.sort(key=lambda x: (-x[0], x[1]))
        chosen = []
        for _, _, dref in scored:
            if len(chosen) >= 5:
                break
            chosen.append(dref)
            used_deck_counts[dref] += 1
        # Guarantee at least 3 decks per pilot
        if len(chosen) < 3:
            for d in all_decks:
                if d["deck"] not in chosen and (set(d["colors"]) & pcols or col_str == "C"):
                    chosen.append(d["deck"])
                    used_deck_counts[d["deck"]] += 1
                    if len(chosen) >= 3:
                        break

        primary_arch = archs[0]
        expanded_band = [skill_band[0], 8 if skill_band[1] >= 7 else skill_band[1]]
        pilots.append({
            "id": pid,
            "name": pname,
            "avatar": pick_color_cosmetic(col_str, "avatar", pid, valid_cosmetics["avatar"]),
            "sleeve": pick_color_cosmetic(col_str, "sleeve", pid, valid_cosmetics["sleeve"]),
            "playmat": pick_color_cosmetic(col_str, "playmat", pid, valid_cosmetics["playmat"]),
            "frame": pick_color_cosmetic(col_str, "frame", pid, valid_cosmetics["frame"]),
            "title": pick_color_cosmetic(col_str, "title", pid, valid_cosmetics["title"]),
            "emoteStyle": EMOTE_BY_ARCH.get(primary_arch, "competitive"),
            "colors": col_str,
            "archetypes": archs,
            "formats": fmts,
            "skillBand": expanded_band,
            "decks": chosen,
        })

    return {"version": 1, "pilots": pilots}


def build_flex_packages(deck_records, verified, views, fmt_rules, card_sets, card_rarities, card_printings):
    """Builds curated, format-legal, verified.txt-only flex-slot swap packages across all 5 priority formats."""
    # Curated package definitions: each targets real decks in data/ladder/decks/<fmt>/
    # Every mainSwap totals 4-8 cards; every sideboardSwap totals 3-5 cards (0 for Commander).
    RAW_PACKAGES = [
        # ---- STANDARD (8 packages) ----
        {
            "id": "std-mono-black-demons-sweep",
            "format": "standard",
            "targets": ["standard/tier1-mono-black-demons.dck"],
            "archetypes": ["midrange"],
            "colors": "B",
            "label": "Removal & Discard Mix",
            "mainSwap": [
                {"out": "Hero's Downfall", "in": "Go for the Throat", "count": 2},
                {"out": "Duress", "in": "Cut Down", "count": 2},
                {"out": "Bitter Triumph", "in": "Anoint with Affliction", "count": 2},
            ],
            "sideboardSwap": [
                {"out": "Stab", "in": "Cut Down", "count": 2},
                {"out": "Pilfer", "in": "Ghost Vacuum", "count": 2},
            ],
        },
        {
            "id": "std-mono-red-burn-grind",
            "format": "standard",
            "targets": ["standard/tier1-mono-red-burn.dck"],
            "archetypes": ["burn", "aggro"],
            "colors": "R",
            "label": "Grindy Burn",
            "mainSwap": [
                {"out": "Shock", "in": "Monastery Swiftspear", "count": 2},
                {"out": "Clockwork Percussionist", "in": "Kumano Faces Kakkazan", "count": 2},
                {"out": "Razorkin Needlehead", "in": "Play with Fire", "count": 2},
            ],
            "sideboardSwap": [
                {"out": "Soul-Guide Lantern", "in": "Ghost Vacuum", "count": 2},
                {"out": "Scorching Dragonfire", "in": "Pyroclasm", "count": 2},
            ],
        },
        {
            "id": "std-jeskai-control-tempo",
            "format": "standard",
            "targets": ["standard/tier1-jeskai-control.dck"],
            "archetypes": ["control"],
            "colors": "WUR",
            "label": "Counter-Heavy",
            "mainSwap": [
                {"out": "Torch the Tower", "in": "Elspeth's Smite", "count": 2},
                {"out": "Stock Up", "in": "Essence Scatter", "count": 2},
                {"out": "Get Lost", "in": "Authority of the Consuls", "count": 2},
            ],
            "sideboardSwap": [
                {"out": "Negate", "in": "Spell Pierce", "count": 2},
                {"out": "Authority of the Consuls", "in": "Disenchant", "count": 2},
            ],
        },
        {
            "id": "std-golgari-demons-removal",
            "format": "standard",
            "targets": ["standard/tier1-golgari-demons.dck"],
            "archetypes": ["midrange"],
            "colors": "BG",
            "label": "Heavy Interaction",
            "mainSwap": [
                {"out": "Maelstrom Pulse", "in": "Go for the Throat", "count": 2},
                {"out": "Nowhere to Run", "in": "Cut Down", "count": 2},
                {"out": "Bitter Triumph", "in": "Withering Torment", "count": 2},
            ],
            "sideboardSwap": [
                {"out": "Strategic Betrayal", "in": "Scavenging Ooze", "count": 2},
                {"out": "Stab", "in": "Pawpatch Formation", "count": 2},
            ],
        },
        {
            "id": "std-esper-tempo-disrupt",
            "format": "standard",
            "targets": ["standard/tier1-esper-midrange.dck"],
            "archetypes": ["tempo"],
            "colors": "WUB",
            "label": "Hand Disruption",
            "mainSwap": [
                {"out": "Nowhere to Run", "in": "Cut Down", "count": 2},
                {"out": "Get Lost", "in": "Go for the Throat", "count": 2},
                {"out": "No More Lies", "in": "Spell Pierce", "count": 2},
            ],
            "sideboardSwap": [
                {"out": "Duress", "in": "Pilfer", "count": 2},
                {"out": "Elspeth's Smite", "in": "Authority of the Consuls", "count": 2},
            ],
        },
        {
            "id": "std-boros-auras-resilient",
            "format": "standard",
            "targets": ["standard/tier1-boros-auras.dck"],
            "archetypes": ["aggro"],
            "colors": "WR",
            "label": "Resilient Aggro",
            "mainSwap": [
                {"out": "Lightning Helix", "in": "Shock", "count": 2},
                {"out": "Feather of Flight", "in": "Lightning Strike", "count": 2},
                {"out": "Gremlin Tamer", "in": "Hired Claw", "count": 2},
            ],
            "sideboardSwap": [
                {"out": "Torch the Tower", "in": "Abrade", "count": 2},
                {"out": "Get Lost", "in": "Disenchant", "count": 2},
            ],
        },
        {
            "id": "std-orzhov-control-grind",
            "format": "standard",
            "targets": ["standard/tier1-orzhov-control.dck"],
            "archetypes": ["control"],
            "colors": "WB",
            "label": "Discard Package",
            "mainSwap": [
                {"out": "Authority of the Consuls", "in": "Elspeth's Smite", "count": 2},
                {"out": "Nowhere to Run", "in": "Go for the Throat", "count": 2},
                {"out": "Shoot the Sheriff", "in": "Bitter Triumph", "count": 2},
            ],
            "sideboardSwap": [
                {"out": "Pilfer", "in": "Deadly Cover-Up", "count": 2},
                {"out": "Elspeth's Smite", "in": "Disenchant", "count": 2},
            ],
        },
        {
            "id": "std-simic-tempo-bounce",
            "format": "standard",
            "targets": ["standard/tier1-simic-tempo.dck"],
            "archetypes": ["tempo"],
            "colors": "UG",
            "label": "Counter-Bounce",
            "mainSwap": [
                {"out": "Spell Pierce", "in": "Essence Scatter", "count": 2},
                {"out": "Deduce", "in": "Stock Up", "count": 2},
                {"out": "Sleight of Hand", "in": "Consider", "count": 2},
            ],
            "sideboardSwap": [
                {"out": "Unsummon", "in": "Snakeskin Veil", "count": 2},
                {"out": "Soul-Guide Lantern", "in": "Scavenging Ooze", "count": 2},
            ],
        },
        # ---- PIONEER (6 packages) ----
        {
            "id": "pio-rakdos-midrange-grind",
            "format": "pioneer",
            "targets": ["pioneer/tier1-rakdos-midrange.dck"],
            "archetypes": ["midrange"],
            "colors": "BR",
            "label": "Anti-Control",
            "mainSwap": [
                {"out": "Go for the Throat", "in": "Bitter Triumph", "count": 2},
                {"out": "Dreadbore", "in": "Cut Down", "count": 2},
                {"out": "Kolaghan's Command", "in": "Shoot the Sheriff", "count": 2},
            ],
            "sideboardSwap": [
                {"out": "Duress", "in": "Feed the Swarm", "count": 2},
                {"out": "Abrade", "in": "Roiling Vortex", "count": 2},
            ],
        },
        {
            "id": "pio-azorius-spirits-counters",
            "format": "pioneer",
            "targets": ["pioneer/tier1-azorius-spirits.dck"],
            "archetypes": ["tempo"],
            "colors": "WU",
            "label": "Counter Suite",
            "mainSwap": [
                {"out": "Slip Out the Back", "in": "Spell Pierce", "count": 2},
                {"out": "Shacklegeist", "in": "Brazen Borrower", "count": 2},
                {"out": "Lofty Denial", "in": "No More Lies", "count": 2},
            ],
            "sideboardSwap": [
                {"out": "Mystical Dispute", "in": "Negate", "count": 2},
                {"out": "Dovin's Veto", "in": "Disenchant", "count": 2},
            ],
        },
        {
            "id": "pio-selesnya-angels-interact",
            "format": "pioneer",
            "targets": ["pioneer/tier1-selesnya-angels.dck"],
            "archetypes": ["tribal"],
            "colors": "WG",
            "label": "Interactive Angels",
            "mainSwap": [
                {"out": "Inspiring Overseer", "in": "Brutal Cathar", "count": 2},
                {"out": "Kayla's Reconstruction", "in": "Elvish Mystic", "count": 2},
                {"out": "Skyclave Apparition", "in": "Shalai, Voice of Plenty", "count": 2},
            ],
            "sideboardSwap": [
                {"out": "Portable Hole", "in": "Authority of the Consuls", "count": 2},
                {"out": "Get Lost", "in": "Scavenging Ooze", "count": 2},
            ],
        },
        {
            "id": "pio-rakdos-sacrifice-disrupt",
            "format": "pioneer",
            "targets": ["pioneer/tier1-rakdos-sacrifice.dck"],
            "archetypes": ["sacrifice"],
            "colors": "BR",
            "label": "Grindy Sacrifice",
            "mainSwap": [
                {"out": "Claim the Firstborn", "in": "Bitter Triumph", "count": 2},
                {"out": "Oni-Cult Anvil", "in": "Fable of the Mirror-Breaker", "count": 2},
                {"out": "Bloodtithe Harvester", "in": "Village Rites", "count": 2},
            ],
            "sideboardSwap": [
                {"out": "Go Blank", "in": "Feed the Swarm", "count": 2},
                {"out": "Abrade", "in": "Rending Volley", "count": 2},
            ],
        },
        {
            "id": "pio-gruul-vehicles-burn",
            "format": "pioneer",
            "targets": ["pioneer/tier1-gruul-vehicles.dck"],
            "archetypes": ["midrange"],
            "colors": "RG",
            "label": "Fast Pressure",
            "mainSwap": [
                {"out": "Abrade", "in": "Lightning Strike", "count": 2},
                {"out": "Migloz, Maze Crusher", "in": "Sentinel of the Nameless City", "count": 2},
                {"out": "Questing Beast", "in": "Glorybringer", "count": 2},
            ],
            "sideboardSwap": [
                {"out": "Scavenging Ooze", "in": "Keen-Eyed Curator", "count": 2},
                {"out": "Rending Volley", "in": "Roiling Vortex", "count": 2},
            ],
        },
        {
            "id": "pio-dimir-control-sweep",
            "format": "pioneer",
            "targets": ["pioneer/tier1-dimir-control.dck"],
            "archetypes": ["control"],
            "colors": "UB",
            "label": "Heavy Countermagic",
            "mainSwap": [
                {"out": "Go for the Throat", "in": "Bitter Triumph", "count": 2},
                {"out": "Cling to Dust", "in": "Negate", "count": 2},
                {"out": "Sinister Sabotage", "in": "Disdainful Stroke", "count": 2},
            ],
            "sideboardSwap": [
                {"out": "Negate", "in": "Spell Pierce", "count": 2},
                {"out": "Mystical Dispute", "in": "Duress", "count": 2},
            ],
        },
        # ---- MODERN (6 packages) ----
        {
            "id": "mod-jund-midrange-disrupt",
            "format": "modern",
            "targets": ["modern/tier1-jund-midrange.dck"],
            "archetypes": ["midrange"],
            "colors": "BRG",
            "label": "Heavy Removal",
            "mainSwap": [
                {"out": "Terminate", "in": "Dismember", "count": 2},
                {"out": "Kolaghan's Command", "in": "Bitter Triumph", "count": 2},
                {"out": "Inquisition of Kozilek", "in": "Scavenging Ooze", "count": 2},
            ],
            "sideboardSwap": [
                {"out": "Abrade", "in": "Nature's Claim", "count": 2},
                {"out": "Scavenging Ooze", "in": "Relic of Progenitus", "count": 2},
            ],
        },
        {
            "id": "mod-azorius-control-counter",
            "format": "modern",
            "targets": ["modern/tier1-azorius-control.dck"],
            "archetypes": ["control"],
            "colors": "WU",
            "label": "Hard Control",
            "mainSwap": [
                {"out": "March of Otherworldly Light", "in": "Path to Exile", "count": 2},
                {"out": "Archmage's Charm", "in": "Mana Leak", "count": 2},
                {"out": "Supreme Verdict", "in": "Wrath of God", "count": 2},
            ],
            "sideboardSwap": [
                {"out": "Mystical Dispute", "in": "Flusterstorm", "count": 2},
                {"out": "Rest in Peace", "in": "Stony Silence", "count": 2},
            ],
        },
        {
            "id": "mod-dimir-tempo-interaction",
            "format": "modern",
            "targets": ["modern/tier1-dimir-tempo.dck"],
            "archetypes": ["tempo"],
            "colors": "UB",
            "label": "Permission Focus",
            "mainSwap": [
                {"out": "Drown in the Loch", "in": "Spell Pierce", "count": 2},
                {"out": "Fatal Push", "in": "Dismember", "count": 2},
                {"out": "Thoughtseize", "in": "Inquisition of Kozilek", "count": 2},
            ],
            "sideboardSwap": [
                {"out": "Mystical Dispute", "in": "Flusterstorm", "count": 2},
                {"out": "Dismember", "in": "Nihil Spellbomb", "count": 2},
            ],
        },
        {
            "id": "mod-boros-aggro-burn",
            "format": "modern",
            "targets": ["modern/tier1-boros-aggro.dck"],
            "archetypes": ["aggro"],
            "colors": "WR",
            "label": "Burn Heavy",
            "mainSwap": [
                {"out": "Lightning Helix", "in": "Lava Spike", "count": 2},
                {"out": "Searing Blaze", "in": "Rift Bolt", "count": 2},
                {"out": "Boros Charm", "in": "Skewer the Critics", "count": 2},
            ],
            "sideboardSwap": [
                {"out": "Wear // Tear", "in": "Smash to Smithereens", "count": 2},
                {"out": "Path to Exile", "in": "Roiling Vortex", "count": 2},
            ],
        },
        {
            "id": "mod-izzet-phoenix-tempo",
            "format": "modern",
            "targets": ["modern/tier1-izzet-phoenix.dck"],
            "archetypes": ["graveyard", "tempo"],
            "colors": "UR",
            "label": "Spell Pierce Tempo",
            "mainSwap": [
                {"out": "Lava Dart", "in": "Spell Pierce", "count": 2},
                {"out": "Chart a Course", "in": "Sleight of Hand", "count": 2},
                {"out": "Opt", "in": "Serum Visions", "count": 2},
            ],
            "sideboardSwap": [
                {"out": "Abrade", "in": "Smash to Smithereens", "count": 2},
                {"out": "Mystical Dispute", "in": "Blood Moon", "count": 2},
            ],
        },
        {
            "id": "mod-selesnya-company-hate",
            "format": "modern",
            "targets": ["modern/tier1-selesnya-company.dck"],
            "archetypes": ["midrange"],
            "colors": "WG",
            "label": "Hatebear Tech",
            "mainSwap": [
                {"out": "Skyclave Apparition", "in": "Path to Exile", "count": 2},
                {"out": "Knight of Autumn", "in": "Tireless Tracker", "count": 2},
                {"out": "Voice of Resurgence", "in": "Reclamation Sage", "count": 2},
            ],
            "sideboardSwap": [
                {"out": "Scavenging Ooze", "in": "Nature's Claim", "count": 2},
                {"out": "Damping Sphere", "in": "Stony Silence", "count": 2},
            ],
        },
        # ---- PAUPER (5 packages) ----
        {
            "id": "pau-blue-terror-tempo",
            "format": "pauper",
            "targets": ["pauper/tier1-blue-terror.dck"],
            "archetypes": ["tempo"],
            "colors": "U",
            "label": "Permission Package",
            "mainSwap": [
                {"out": "Consider", "in": "Spell Pierce", "count": 2},
                {"out": "Deep Analysis", "in": "Dispel", "count": 2},
                {"out": "Mental Note", "in": "Negate", "count": 2},
            ],
            "sideboardSwap": [
                {"out": "Dispel", "in": "Annul", "count": 2},
                {"out": "Hydroblast", "in": "Blue Elemental Blast", "count": 2},
            ],
        },
        {
            "id": "pau-golgari-garden-control",
            "format": "pauper",
            "targets": ["pauper/meta-golgari-garden.dck"],
            "archetypes": ["control", "graveyard"],
            "colors": "BG",
            "label": "Edict Heavy",
            "mainSwap": [
                {"out": "Cut Down", "in": "Cast Down", "count": 2},
                {"out": "Campfire", "in": "Chainer's Edict", "count": 2},
                {"out": "Tithing Blade", "in": "Duress", "count": 2},
            ],
            "sideboardSwap": [
                {"out": "Diabolic Edict", "in": "Suffocating Fumes", "count": 1},
                {"out": "Moment's Peace", "in": "Naturalize", "count": 1},
                {"out": "Drown in Sorrow", "in": "Relic of Progenitus", "count": 2},
            ],
        },
        {
            "id": "pau-mono-red-aggro-burn",
            "format": "pauper",
            "targets": ["pauper/meta-red-deck-wins.dck"],
            "archetypes": ["burn", "aggro"],
            "colors": "R",
            "label": "Artifact & Burn Flex",
            "mainSwap": [
                {"out": "Chain Lightning", "in": "Lava Spike", "count": 2},
                {"out": "Fireblast", "in": "Rift Bolt", "count": 2},
                {"out": "Goblin Tomb Raider", "in": "Skewer the Critics", "count": 2},
            ],
            "sideboardSwap": [
                {"out": "Cast into the Fire", "in": "Smash to Smithereens", "count": 2},
                {"out": "Pyroblast", "in": "Fiery Cannonade", "count": 2},
            ],
        },
        {
            "id": "pau-dimir-control-faeries",
            "format": "pauper",
            "targets": ["pauper/meta-dimir-control.dck"],
            "archetypes": ["control", "tempo"],
            "colors": "UB",
            "label": "Edict & Counter",
            "mainSwap": [
                {"out": "Agony Warp", "in": "Cast Down", "count": 2},
                {"out": "Preordain", "in": "Dispel", "count": 2},
                {"out": "Brainstorm", "in": "Duress", "count": 2},
            ],
            "sideboardSwap": [
                {"out": "Dispel", "in": "Spell Pierce", "count": 2},
                {"out": "Duress", "in": "Suffocating Fumes", "count": 2},
            ],
        },
        {
            "id": "pau-grixis-affinity-tech",
            "format": "pauper",
            "targets": ["pauper/tier1-grixis-affinity.dck"],
            "archetypes": ["midrange"],
            "colors": "UBR",
            "label": "Anti-Artifact Mirror",
            "mainSwap": [
                {"out": "Galvanic Blast", "in": "Cast into the Fire", "count": 2},
                {"out": "Thoughtcast", "in": "Duress", "count": 2},
                {"out": "Reckoner's Bargain", "in": "Pyroblast", "count": 2},
            ],
            "sideboardSwap": [
                {"out": "Pyroblast", "in": "Hydroblast", "count": 2},
                {"out": "Cast into the Fire", "in": "Relic of Progenitus", "count": 2},
            ],
        },
        # ---- COMMANDER (5 packages, 4-5 singleton maindeck swaps using cards not already in the 99) ----
        {
            "id": "cmd-talrand-control-counters",
            "format": "commander",
            "targets": ["commander/tier1-talrand-control.dck"],
            "archetypes": ["control"],
            "colors": "U",
            "label": "Extra Countermagic",
            "mainSwap": [
                {"out": "Opt", "in": "Disdainful Stroke", "count": 1},
                {"out": "Consider", "in": "Essence Scatter", "count": 1},
                {"out": "Unsummon", "in": "Mystical Dispute", "count": 1},
                {"out": "Serum Visions", "in": "Memory Deluge", "count": 1},
                {"out": "Preordain", "in": "Stock Up", "count": 1},
            ],
            "sideboardSwap": [],
        },
        {
            "id": "cmd-tatyova-landfall-ramp",
            "format": "commander",
            "targets": ["commander/tier1-tatyova-landfall.dck"],
            "archetypes": ["ramp"],
            "colors": "UG",
            "label": "Interaction Package",
            "mainSwap": [
                {"out": "Rampant Growth", "in": "Three Visits", "count": 1},
                {"out": "Cultivate", "in": "Heroic Intervention", "count": 1},
                {"out": "Harmonize", "in": "Rishkar's Expertise", "count": 1},
                {"out": "Negate", "in": "Mystical Dispute", "count": 1},
                {"out": "Explore", "in": "Stock Up", "count": 1},
            ],
            "sideboardSwap": [],
        },
        {
            "id": "cmd-sram-auras-protect",
            "format": "commander",
            "targets": ["commander/tier1-sram-auras.dck"],
            "archetypes": ["aggro"],
            "colors": "W",
            "label": "Protection Suite",
            "mainSwap": [
                {"out": "Disenchant", "in": "Teferi's Protection", "count": 1},
                {"out": "Gods Willing", "in": "Flawless Maneuver", "count": 1},
                {"out": "Hyena Umbra", "in": "Austere Command", "count": 1},
                {"out": "Pacifism", "in": "Get Lost", "count": 1},
                {"out": "Mesa Enchantress", "in": "Skyclave Apparition", "count": 1},
            ],
            "sideboardSwap": [],
        },
        {
            "id": "cmd-ghalta-stompy-ramp",
            "format": "commander",
            "targets": ["commander/tier2-ghalta-stompy.dck"],
            "archetypes": ["ramp"],
            "colors": "G",
            "label": "Overrun & Draw",
            "mainSwap": [
                {"out": "Rampant Growth", "in": "Nature's Lore", "count": 1},
                {"out": "Harmonize", "in": "Rishkar's Expertise", "count": 1},
                {"out": "Reclamation Sage", "in": "Beast Within", "count": 1},
                {"out": "Wild Growth", "in": "Heroic Intervention", "count": 1},
            ],
            "sideboardSwap": [],
        },
        {
            "id": "cmd-ghoulcaller-gisa-sac",
            "format": "commander",
            "targets": ["commander/tier2-ghoulcaller-gisa.dck"],
            "archetypes": ["sacrifice"],
            "colors": "B",
            "label": "Reanimation Tech",
            "mainSwap": [
                {"out": "Murder", "in": "Deadly Rollick", "count": 1},
                {"out": "Feed the Swarm", "in": "Dread Return", "count": 1},
                {"out": "Diabolic Tutor", "in": "Bitter Triumph", "count": 1},
                {"out": "Duress", "in": "Fatal Push", "count": 1},
                {"out": "Sign in Blood", "in": "Sheoldred, the Apocalypse", "count": 1},
            ],
            "sideboardSwap": [],
        },
    ]

    # Map deck ref -> main/sb counters for strict validation & auto-trimming to actual present cards
    by_ref = {r["deck"]: r for r in deck_records}
    printings = {}
    validated_packages = []

    for pkg in RAW_PACKAGES:
        fmt = pkg["format"]
        target_refs = [t for t in pkg["targets"] if t in by_ref]
        if not target_refs:
            continue
        rec = by_ref[target_refs[0]]
        main_c = Counter({c: q for q, _, c in rec["main"]})
        sb_c = Counter({c: q for q, _, c in rec["sb"]})
        is_singleton = fmt in ("commander", "brawl")
        max_copies = 1 if is_singleton else 4

        clean_main = []
        used_out_main = Counter()
        for sw in pkg["mainSwap"]:
            out_card, in_card, cnt = sw["out"], sw["in"], int(sw["count"])
            if in_card not in verified or not bd.is_card_legal(in_card, fmt, fmt_rules, card_sets, card_rarities):
                continue
            # If out_card is not in target deck, pick a real non-land card of the same deck as fallback
            if main_c.get(out_card, 0) <= used_out_main[out_card]:
                fallback_out = None
                for cand, qty in main_c.most_common():
                    if cand in ALL_BASICS or "LAND" in set(views.get(cand, {}).get("cardTypes") or []):
                        continue
                    if cand == in_card or qty - used_out_main[cand] < cnt:
                        continue
                    fallback_out = cand
                    break
                if not fallback_out:
                    continue
                out_card = fallback_out
            avail_out = main_c[out_card] - used_out_main[out_card]
            room_in = max_copies - (main_c.get(in_card, 0) + (0 if is_singleton else sb_c.get(in_card, 0)))
            actual = min(cnt, avail_out, room_in)
            if actual > 0:
                clean_main.append({"out": out_card, "in": in_card, "count": actual})
                used_out_main[out_card] += actual
                sc, num = bd.printing_for(in_card, views, fmt, fmt_rules, card_printings)
                printings[in_card] = {"setCode": sc, "cardNumber": num}

        clean_sb = []
        used_out_sb = Counter()
        if not is_singleton:
            for sw in pkg["sideboardSwap"]:
                out_card, in_card, cnt = sw["out"], sw["in"], int(sw["count"])
                if in_card not in verified or not bd.is_card_legal(in_card, fmt, fmt_rules, card_sets, card_rarities):
                    continue
                if sb_c.get(out_card, 0) <= used_out_sb[out_card]:
                    fallback_out = None
                    for cand, qty in sb_c.most_common():
                        if cand == in_card or qty - used_out_sb[cand] < cnt:
                            continue
                        fallback_out = cand
                        break
                    if not fallback_out:
                        continue
                    out_card = fallback_out
                avail_out = sb_c[out_card] - used_out_sb[out_card]
                room_in = 4 - (main_c.get(in_card, 0) + sb_c.get(in_card, 0))
                actual = min(cnt, avail_out, room_in)
                if actual > 0:
                    clean_sb.append({"out": out_card, "in": in_card, "count": actual})
                    used_out_sb[out_card] += actual
                    sc, num = bd.printing_for(in_card, views, fmt, fmt_rules, card_printings)
                    printings[in_card] = {"setCode": sc, "cardNumber": num}

        if sum(s["count"] for s in clean_main) >= 4:
            validated_packages.append({
                "id": pkg["id"],
                "format": fmt,
                "targets": target_refs,
                "archetypes": pkg["archetypes"],
                "colors": pkg["colors"],
                "label": pkg["label"],
                "mainSwap": clean_main,
                "sideboardSwap": clean_sb,
            })

    # Also add generic archetype fallback packages per priority Constructed format so every deck can flex
    GENERIC_FALLBACKS = [
        ("standard", ["aggro", "burn"], "R", "std-generic-red-flex", "Burn Flex",
         [("Shock", "Burst Lightning", 2), ("Lightning Strike", "Abrade", 2)],
         [("Torch the Tower", "Scorching Dragonfire", 2), ("Abrade", "Pyroclasm", 2)]),
        ("standard", ["midrange", "control"], "B", "std-generic-black-flex", "Removal Flex",
         [("Shoot the Sheriff", "Bitter Triumph", 2), ("Nowhere to Run", "Duress", 2)],
         [("Duress", "Pilfer", 2), ("Stab", "Withering Torment", 2)]),
        ("modern", ["aggro", "burn", "midrange"], "R", "mod-generic-red-flex", "Red Flex",
         [("Searing Blaze", "Abrade", 2), ("Lava Spike", "Burst Lightning", 2)],
         [("Abrade", "Smash to Smithereens", 2), ("Roiling Vortex", "Pyroclasm", 2)]),
        ("modern", ["control", "tempo"], "U", "mod-generic-blue-flex", "Permission Flex",
         [("Consider", "Opt", 2), ("Spell Pierce", "Negate", 2)],
         [("Mystical Dispute", "Flusterstorm", 2), ("Negate", "Hurkyl's Recall", 2)]),
        ("pioneer", ["midrange", "control"], "B", "pio-generic-black-flex", "Black Flex",
         [("Go for the Throat", "Bitter Triumph", 2), ("Fatal Push", "Duress", 2)],
         [("Duress", "Go Blank", 2), ("Feed the Swarm", "Unlicensed Hearse", 2)]),
        ("pauper", ["tempo", "control"], "U", "pau-generic-blue-flex", "Blue Flex",
         [("Opt", "Preordain", 2), ("Dispel", "Spell Pierce", 2)],
         [("Hydroblast", "Blue Elemental Blast", 2), ("Annul", "Negate", 2)]),
    ]
    for fmt, archs, cols, pid, label, m_swaps, s_swaps in GENERIC_FALLBACKS:
        ms, ss = [], []
        for o, i, c in m_swaps:
            if i in verified and bd.is_card_legal(i, fmt, fmt_rules, card_sets, card_rarities):
                ms.append({"out": o, "in": i, "count": c})
                sc, num = bd.printing_for(i, views, fmt, fmt_rules, card_printings)
                printings[i] = {"setCode": sc, "cardNumber": num}
        for o, i, c in s_swaps:
            if i in verified and bd.is_card_legal(i, fmt, fmt_rules, card_sets, card_rarities):
                ss.append({"out": o, "in": i, "count": c})
                sc, num = bd.printing_for(i, views, fmt, fmt_rules, card_printings)
                printings[i] = {"setCode": sc, "cardNumber": num}
        if ms:
            validated_packages.append({
                "id": pid,
                "format": fmt,
                "targets": [],
                "archetypes": archs,
                "colors": cols,
                "label": label,
                "mainSwap": ms,
                "sideboardSwap": ss,
            })

    return {"version": 1, "printings": dict(sorted(printings.items())), "packages": validated_packages}


def main():
    verified = {line.strip() for line in open(VERIFIED_PATH, encoding="utf-8") if line.strip()}
    opener = gzip.open if VIEWS_PATH.endswith(".gz") else open
    with opener(VIEWS_PATH, "rt", encoding="utf-8") as f:
        views = json.load(f)
    cosmetics = json.load(open(COSMETICS_PATH, encoding="utf-8"))
    playbooks = json.load(open(PLAYBOOKS_PATH, encoding="utf-8")) if os.path.exists(PLAYBOOKS_PATH) else {"decks": {}, "profiles": {}}
    pb_decks = playbooks.get("decks", {})
    pb_profiles = set(playbooks.get("profiles", {}).keys())
    fmt_rules, card_sets, card_rarities, card_printings = bd.load_legality_index()

    valid_cosmetics = defaultdict(set)
    for item in cosmetics:
        if item["kind"] in ("avatar", "sleeve", "playmat", "frame", "title") and not item.get("rank") and not item.get("mastery") and not item.get("ladder"):
            valid_cosmetics[item["kind"]].add(item["id"])

    # Load existing calibrated data/ladder/bots.json first (falling back to legacy bots.json)
    # so all calibrated ratings, RDs, game counts, and calibration metadata are preserved.
    prev = {}
    old_by_id = {}
    old_by_fmt_stem_skill = {}
    seed_path = OUT_BOTS if os.path.exists(OUT_BOTS) else PREV_BOTS_PATH
    if os.path.exists(seed_path):
        prev = json.load(open(seed_path, encoding="utf-8"))
        for b in prev.get("bots", []):
            old_by_id[b["id"]] = b
            # Also index by (format, normalized_stem, skill) so upgrades inherit calibrated ratings
            d = b["deck"]
            base = os.path.splitext(os.path.basename(d))[0]
            if base.startswith("ladder-"):
                base = base[len("ladder-"):]
            key = (b["format"], base, b["skill"])
            if key not in old_by_fmt_stem_skill or b.get("generation", 1) > old_by_fmt_stem_skill[key].get("generation", 1):
                old_by_fmt_stem_skill[key] = b

    used_names = set()

    def name_for(seed, prefer=None):
        if prefer and prefer not in used_names:
            used_names.add(prefer)
            return prefer
        n = h(seed)
        for k in range(len(GIVEN) * len(FAMILY_NAMES)):
            cand = GIVEN[(n + k) % len(GIVEN)] + " " + FAMILY_NAMES[(n // len(GIVEN) + k * 7) % len(FAMILY_NAMES)]
            if cand not in used_names:
                used_names.add(cand)
                return cand
        raise SystemExit("ran out of persona names")

    # 1. Scan all canonical decks in data/ladder/decks/<fmt>/ and data/ladder/brews/<fmt>/
    deck_records = []
    for fmt in FORMATS:
        fdir = os.path.join(LADDER_DECKS, fmt)
        if os.path.isdir(fdir):
            for fn in sorted(os.listdir(fdir)):
                if not fn.endswith(".dck"):
                    continue
                stem = os.path.splitext(fn)[0]
                kind = kind_of(stem)
                if kind is None:
                    continue
                path = os.path.join(fdir, fn)
                dname, main_e, sb_e = bd.parse_dck(path)
                deck_ref = f"{fmt}/{fn}"
                cols = true_deck_colors(fmt, main_e, sb_e, views)
                nonbasics = {c for _, _, c in main_e if c not in ALL_BASICS}
                # Resolve playbook key
                pb_key = None
                if f"ladder/{fmt}/{stem}" in pb_decks:
                    pb_key = f"ladder/{fmt}/{stem}"
                elif f"{fmt}/{stem}" in pb_decks:
                    pb_key = f"{fmt}/{stem}"
                pb_meta = pb_decks.get(pb_key, {}) if pb_key else {}
                inferred = infer_archetype(stem, dname)
                pb_arch = pb_meta.get("archetype")
                arch = inferred if (not pb_arch or (pb_arch == "midrange" and inferred != "midrange")) else pb_arch
                if arch not in pb_profiles:
                    arch = inferred
                deck_records.append({
                    "format": fmt,
                    "stem": stem,
                    "deck": deck_ref,
                    "path": path,
                    "deckName": dname,
                    "kind": kind,
                    "tier": pb_meta.get("tier") or tier_of(kind),
                    "archetype": arch,
                    "colors": cols,
                    "main": main_e,
                    "sb": sb_e,
                    "sbCount": sum(x[0] for x in sb_e),
                    "nonbasics": nonbasics,
                    "pbKey": pb_key,
                    "pbMeta": pb_meta,
                    "isBrew": False,
                })

        # Procedural FNM Brews
        bdir = os.path.join(LADDER_BREWS, fmt)
        if os.path.isdir(bdir):
            for fn in sorted(os.listdir(bdir)):
                if not fn.endswith(".dck"):
                    continue
                stem = os.path.splitext(fn)[0]
                path = os.path.join(bdir, fn)
                dname, main_e, sb_e = bd.parse_dck(path)
                deck_ref = f"brews/{fmt}/{fn}"
                cols = true_deck_colors(fmt, main_e, sb_e, views)
                nonbasics = {c for _, _, c in main_e if c not in ALL_BASICS}
                arch = infer_archetype(stem, dname)
                deck_records.append({
                    "format": fmt,
                    "stem": stem,
                    "deck": deck_ref,
                    "path": path,
                    "deckName": dname,
                    "kind": "brew",
                    "tier": "brew",
                    "archetype": arch,
                    "colors": cols,
                    "main": main_e,
                    "sb": sb_e,
                    "sbCount": sum(x[0] for x in sb_e),
                    "nonbasics": nonbasics,
                    "pbKey": None,
                    "pbMeta": {},
                    "isBrew": True,
                })

    families = compute_families(deck_records)

    # 2. Assemble bots across all 7 formats with fair hidden-info pins and clean rating calibration
    bots = []
    # Track ratings per format to break synthetic ties deterministically
    used_ratings_by_fmt = defaultdict(Counter)

    for rec in deck_records:
        fmt = rec["format"]
        stem = rec["stem"]
        kind = rec["kind"]
        arch = rec["archetype"]
        cols = rec["colors"]
        fam = families[rec["deck"]]

        if rec["isBrew"]:
            # Alternate skill 1 and skill 3 across brews for Bronze-Gold diversity
            idx_hash = h(rec["deck"]) % 3
            skills_list = [1] if idx_hash == 0 else [3]
        else:
            skills_list = BANDS.get(kind, [5])

        for skill in skills_list:
            # Determine generation & ID
            is_top_gen3 = (skill == 7)
            gen = 3 if is_top_gen3 else (2 if skill == 5 else 1)

            if rec["isBrew"]:
                bot_id = f"{fmt}-{stem}-s{skill}"
            elif kind in ("tier1", "tier2", "rogue"):
                bot_id = f"{fmt}-l-{stem}-s{skill}-g{gen}"
            elif kind == "meta" and skill == 7:
                bot_id = f"{fmt}-{stem}-s7-g3"
            else:
                bot_id = f"{fmt}-{stem}-s{skill}"

            # Playbook selection
            if rec["pbKey"] and (skill >= 5):
                chosen_pb = rec["pbKey"]
            else:
                chosen_pb = f"profile:{arch}" if arch in pb_profiles else "profile:midrange"

            ai_str = AI_PINS[skill] + f"+playbook={chosen_pb}"

            # Queue eligibility (Modern now supports League with starter/act1/act2/budget/rogue/tier2/brew!)
            queues = None
            if kind == "budget":
                queues = ["league"]
            elif kind in ("meta", "tier1") and skill == 7 and fmt in ("standard", "pioneer", "modern"):
                queues = ["open"]

            # Look up prior record for persona/rating continuity
            before = old_by_id.get(bot_id)
            if not before:
                before = old_by_id.get(f"{fmt}-l-{stem}-s{skill}-g2") or old_by_id.get(f"{fmt}-{stem}-s{skill}-g2") or old_by_fmt_stem_skill.get((fmt, stem, skill))

            # Color-matched persona (keeping historical name when available)
            prefer_name = before["persona"]["name"] if before and before.get("persona") else None
            persona = {
                "name": name_for(bot_id, prefer=prefer_name),
                "avatar": pick_color_cosmetic(cols, "avatar", bot_id, valid_cosmetics["avatar"]),
                "sleeve": pick_color_cosmetic(cols, "sleeve", bot_id, valid_cosmetics["sleeve"]),
                "playmat": pick_color_cosmetic(cols, "playmat", bot_id, valid_cosmetics["playmat"]),
                "frame": pick_color_cosmetic(cols, "frame", bot_id, valid_cosmetics["frame"]),
                "title": pick_color_cosmetic(cols, "title", bot_id, valid_cosmetics["title"]),
            }

            prior = 1000 + PRIOR_DECK.get(kind, 150) + PRIOR_SKILL[skill] + (30 if gen >= 2 else 0)

            # Determine clean rating: preserve real calibrated ratings verbatim (games > 0)
            # while keeping uncalibrated entries cleanly seeded and tie-free.
            raw_rating = before.get("rating") if before else None
            was_calibrated = bool(before and int(before.get("games", 0)) > 0 and raw_rating is not None)
            if was_calibrated:
                rating = int(raw_rating)
                rd = int(before.get("rd", 45))
                games = int(before.get("games", 0))
                won = int(before.get("won", 0))
                drew = int(before.get("drew", 0))
                lost = int(before.get("lost", 0))
            elif rec["isBrew"]:
                # Bronze-Gold brew band: 1030..1290
                rating = (1035 if skill == 1 else 1175) + (h(bot_id + ":r") % 95)
                rd = 75
                games = 0
                won = drew = lost = 0
            elif raw_rating is not None:
                rating = int(raw_rating)
                rd = int(before.get("rd", 45))
                games = 0
                won = drew = lost = 0
            else:
                # Realistic initial rating for newly ingested decks (tier1/tier2/rogue/budget/modern school)
                jitter = (h(bot_id + ":r") % 70) - 35
                rating = prior - 60 + jitter
                rd = 65
                games = 0
                won = drew = lost = 0

            if not was_calibrated:
                min_floor = {1: 980, 3: 1060, 5: 1160, 7: 1320}[skill]
                if bot_id == f"{fmt}-starter-s1":
                    rating = 1000
                else:
                    if rating < min_floor:
                        rating = min_floor + (h(bot_id + ":floor") % 55)
                    if rating > 1685:
                        rating = 1645 + (rating - 1685) // 4
                        rating = min(rating, 1685)

                if skill == 7 and kind in ("tier1", "meta") and arch in ("control", "combo", "tempo", "graveyard"):
                    if rating < 1525:
                        rating = 1535 + (h(bot_id + ":s7boost") % 125)

                if bot_id != f"{fmt}-starter-s1":
                    offset = 0
                    while used_ratings_by_fmt[fmt][rating] >= 2:
                        offset += 1
                        delta = ((offset + 1) // 2) * (1 if offset % 2 == 1 else -1) * 7
                        cand_r = max(min_floor, min(1685, rating + delta))
                        if used_ratings_by_fmt[fmt][cand_r] < 2:
                            rating = cand_r
                            break
                        if offset > 40:
                            break
            used_ratings_by_fmt[fmt][rating] += 1

            bot = {
                "id": bot_id,
                "format": fmt,
                "deck": rec["deck"],
                "deckName": rec["deckName"],
                "colors": cols,
                "kind": kind,
                "archetype": arch,
                "tier": rec["tier"],
                "family": fam,
                "sideboardCount": rec["sbCount"],
                "skill": skill,
                "search": SKILLS[skill],
                "ai": ai_str,
                "generation": gen,
                "prior": prior,
                "playbook": chosen_pb,
                "persona": persona,
                "rating": rating,
                "rd": rd,
                "games": games,
                "won": won,
                "drew": drew,
                "lost": lost,
            }
            if rec["pbMeta"].get("tagline"):
                bot["tagline"] = rec["pbMeta"]["tagline"]
            if rec["pbMeta"].get("keyCards"):
                bot["keyCards"] = rec["pbMeta"]["keyCards"]
            if queues:
                bot["queues"] = queues
            bots.append(bot)

    # 2b. Add Gen 4 Mythic Boss tier (skill: 8, generation: 4, tier: "meta") across all 5 priority formats:
    # 18 distinct-family Tier-1 / top Tier-2 decks per format covering every available macro-archetype.
    s7_rating_by_deck = {}
    for b in bots:
        if b["skill"] == 7:
            s7_rating_by_deck[b["deck"]] = max(s7_rating_by_deck.get(b["deck"], 0), int(b.get("rating", 1300)))

    tier_prio = {"tier1": 4, "meta": 3, "tier2": 2, "act3": 2, "act2": 1, "rogue": 1}
    for fmt in PRIORITY_FORMATS:
        cands = [
            r for r in deck_records
            if r["format"] == fmt and not r["isBrew"] and r["kind"] in tier_prio
        ]
        # Rank candidates by tier priority then calibrated s7 rating
        cands.sort(key=lambda r: (tier_prio[r["kind"]], s7_rating_by_deck.get(r["deck"], 1300), r["deck"]), reverse=True)

        selected = []
        used_fams = set()
        seen_archs = set()

        # Pass 1: pick the strongest distinct-family representative for every macro-archetype
        for target_arch in ("aggro", "midrange", "control", "tempo", "combo", "sacrifice", "ramp", "tribal", "graveyard", "burn"):
            for r in cands:
                fam = families[r["deck"]]
                if r["archetype"] == target_arch and fam not in used_fams:
                    selected.append(r)
                    used_fams.add(fam)
                    seen_archs.add(target_arch)
                    break

        # Pass 2: fill remaining slots up to MYTHIC_BOSSES_PER_FORMAT with highest-ranked distinct families
        # prioritizing Tier-1 / meta and archetype balance (at most 4 bosses of any single archetype)
        arch_counts = Counter(r["archetype"] for r in selected)
        for max_per_arch in (3, 5, 99):
            for r in cands:
                if len(selected) >= MYTHIC_BOSSES_PER_FORMAT:
                    break
                fam = families[r["deck"]]
                if fam in used_fams:
                    continue
                if arch_counts[r["archetype"]] >= max_per_arch:
                    continue
                selected.append(r)
                used_fams.add(fam)
                arch_counts[r["archetype"]] += 1

        for r in selected:
            stem = r["stem"]
            kind = r["kind"]
            arch = r["archetype"]
            cols = r["colors"]
            fam = families[r["deck"]]
            bot_id = f"{fmt}-boss-{stem}-s8-g4"
            chosen_pb = r["pbKey"] if r["pbKey"] else (f"profile:{arch}" if arch in pb_profiles else "profile:midrange")
            ai_str = AI_PINS[8] + f"+playbook={chosen_pb}"
            before = old_by_id.get(bot_id)
            prefer_name = before["persona"]["name"] if before and before.get("persona") else None
            persona = {
                "name": name_for(bot_id, prefer=prefer_name),
                "avatar": pick_color_cosmetic(cols, "avatar", bot_id, valid_cosmetics["avatar"]),
                "sleeve": pick_color_cosmetic(cols, "sleeve", bot_id, valid_cosmetics["sleeve"]),
                "playmat": pick_color_cosmetic(cols, "playmat", bot_id, valid_cosmetics["playmat"]),
                "frame": "frame-mythic" if "frame-mythic" in valid_cosmetics["frame"] else pick_color_cosmetic(cols, "frame", bot_id, valid_cosmetics["frame"]),
                "title": pick_color_cosmetic(cols, "title", bot_id, valid_cosmetics["title"]),
            }
            # Prior anchored above top s7 (~1680..1760) so --fixed pairs against top calibrated field
            base_s7 = s7_rating_by_deck.get(r["deck"], 1480)
            prior = max(1660, min(1780, base_s7 + 150))
            if before and int(before.get("games", 0)) > 0 and before.get("rating") is not None:
                rating = int(before["rating"])
                rd = int(before.get("rd", 65))
                games = int(before.get("games", 0))
                won = int(before.get("won", 0))
                drew = int(before.get("drew", 0))
                lost = int(before.get("lost", 0))
            else:
                rating = prior
                rd = 90
                games = 0
                won = drew = lost = 0

            boss = {
                "id": bot_id,
                "format": fmt,
                "deck": r["deck"],
                "deckName": r["deckName"],
                "colors": cols,
                "kind": kind,
                "archetype": arch,
                "tier": "meta",
                "family": fam,
                "sideboardCount": r["sbCount"],
                "skill": 8,
                "search": SKILLS[8],
                "ai": ai_str,
                "generation": 4,
                "prior": prior,
                "playbook": chosen_pb,
                "persona": persona,
                "rating": rating,
                "rd": rd,
                "games": games,
                "won": won,
                "drew": drew,
                "lost": lost,
                "queues": ["open"],
            }
            if r["pbMeta"].get("tagline"):
                boss["tagline"] = r["pbMeta"]["tagline"]
            if r["pbMeta"].get("keyCards"):
                boss["keyCards"] = r["pbMeta"]["keyCards"]
            bots.append(boss)

    anchors = {fmt: f"{fmt}-starter-s1" for fmt in FORMATS}
    calibration = dict(prev.get("calibration") or {})
    calibration["skills"] = {str(k): v for k, v in AI_PINS.items()}

    out_bots = {
        "about": "Canonical Rust-served ladder bots (Gen 3 Diamond + Gen 4 Mythic Boss net=mythic AI, 7 formats, "
                 "Jaccard family clusters, Modern League budget bots, and procedural Bronze-Gold FNM brews).",
        "version": 3,
        "anchors": anchors,
        "calibration": calibration,
        "bots": bots,
    }

    os.makedirs(LADDER_DIR, exist_ok=True)
    with open(OUT_BOTS, "w", encoding="utf-8") as f:
        json.dump(out_bots, f, indent=2, ensure_ascii=False)
        f.write("\n")

    pilots_doc = build_pilots(bots, valid_cosmetics)
    with open(OUT_PILOTS, "w", encoding="utf-8") as f:
        json.dump(pilots_doc, f, indent=2, ensure_ascii=False)
        f.write("\n")

    flex_doc = build_flex_packages(deck_records, verified, views, fmt_rules, card_sets, card_rarities, card_printings)
    with open(OUT_FLEX, "w", encoding="utf-8") as f:
        json.dump(flex_doc, f, indent=2, ensure_ascii=False)
        f.write("\n")

    # Summary
    for fmt in FORMATS:
        fb = [b for b in bots if b["format"] == fmt]
        non_brew_decks = {b["deck"] for b in fb if b["tier"] != "brew"}
        brew_decks = {b["deck"] for b in fb if b["tier"] == "brew"}
        fams = {b["family"] for b in fb}
        league_b = [b for b in fb if not b.get("queues") or "league" in b["queues"]]
        s7 = [b for b in fb if b["skill"] == 7]
        s8 = [b for b in fb if b["skill"] == 8]
        s8_archs = sorted({b["archetype"] for b in s8})
        ratings = [b["rating"] for b in fb]
        print(
            f"  {fmt:9s}: {len(fb):3d} bots ({len(non_brew_decks):2d} base + {len(brew_decks):2d} brews, "
            f"{len(fams):2d} families, {len(league_b):3d} league, {len(s7):2d} s7, {len(s8):2d} s8 {s8_archs}, "
            f"rating={min(ratings)}..{max(ratings)})"
        )
    print(f"Wrote {len(bots)} bots -> {os.path.relpath(OUT_BOTS)}")
    print(f"Wrote {len(pilots_doc['pilots'])} decoupled pilots -> {os.path.relpath(OUT_PILOTS)}")
    print(f"Wrote {len(flex_doc['packages'])} flex packages ({len(flex_doc['printings'])} printings) -> {os.path.relpath(OUT_FLEX)}")


if __name__ == "__main__":
    main()
