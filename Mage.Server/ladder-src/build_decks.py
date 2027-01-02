#!/usr/bin/env python3
"""Generates the canonical Rust-served ladder deck pool under data/ladder/:
  - data/ladder/decks/<format>/*.dck (all 7 formats: migrated school decks with
    verified-card fixes and 15-card sideboards, curated Gen 2 ladder decks,
    unused verified meta-decks, and Modern budget decks for League)
  - data/ladder/brews/<format>/*.dck (30 procedural Karsten-manabase FNM brews
    per Constructed priority format: standard, modern, pioneer, pauper)
  - data/ladder/brews/index.json (brew manifest)
  - data/ladder/playbooks.json (profiles + per-deck playbooks with full 5-matchup
    Bo3 sideboard plans including vs_midrange and vs_artifacts_enchantments)

Every card is checked against rust/crates/playmat-engine/cards/verified.txt and
exact format legality from data/formats/*.toml, data/boosters/*.toml, and
Mage.Sets/src/mage/sets/*.java.
"""
import glob
import gzip
import hashlib
import json
import os
import random
import re
import sys
import tomllib
from collections import Counter, defaultdict

HERE = os.path.dirname(os.path.abspath(__file__))
SERVER = os.path.dirname(HERE)
REPO = os.path.dirname(SERVER)
VIEWS_PATH = os.path.join(REPO, "rust", "crates", "playmat-engine", "cards", "views.json.gz")
VERIFIED_PATH = os.path.join(REPO, "rust", "crates", "playmat-engine", "cards", "verified.txt")
CAREER_DECKS = os.path.join(REPO, "data", "career", "campaigns", "decks")
META_DECKS_DIR = os.path.join(REPO, "Mage.Web.Client", "public", "meta-decks")
LADDER_DIR = os.path.join(REPO, "data", "ladder")
LADDER_DECKS = os.path.join(LADDER_DIR, "decks")
LADDER_BREWS = os.path.join(LADDER_DIR, "brews")
BASE_PLAYBOOKS = os.path.join(SERVER, "src", "main", "resources", "ladder", "playbooks.json")
OUT_PLAYBOOKS = os.path.join(LADDER_DIR, "playbooks.json")
FORMATS_DIR = os.path.join(REPO, "data", "formats")
BOOSTERS_DIR = os.path.join(REPO, "data", "boosters")
MAGE_SETS_DIR = os.path.join(REPO, "Mage.Sets", "src", "mage", "sets")

ALL_FORMATS = ["standard", "pioneer", "modern", "pauper", "commander", "brawl", "legacy"]
CONSTRUCTED_FORMATS = ["standard", "pioneer", "modern", "pauper", "legacy"]
BREW_FORMATS = ["standard", "modern", "pioneer", "pauper"]

# Preferred printings for basic lands (FDN / TRK are universally Standard+Pioneer+Modern legal)
BASIC_PRINTINGS = {
    "Plains": ("FDN", "273"),
    "Island": ("FDN", "275"),
    "Swamp": ("FDN", "277"),
    "Mountain": ("FDN", "279"),
    "Forest": ("FDN", "281"),
}

# Each entry:
#   (format, slug, name, tier, archetype, profile, tagline, main_list, sb_list, playbook_extra)
# main_list / sb_list: [(count, card_name), ...]
DECKS = [
    # ===================== STANDARD (+20 -> 40 total) =====================
    (
        "standard", "tier1-mono-black-demons", "Mono-Black Demons", "meta", "midrange", "midrange",
        "Hand disruption and Unholy Annex demon beats",
        [
            (4, "Deep-Cavern Bat"), (4, "Preacher of the Schism"), (4, "Unstoppable Slasher"),
            (3, "Bloodletter of Aclazotz"), (2, "Vein Ripper"), (4, "Unholy Annex // Ritual Chamber"),
            (4, "Shoot the Sheriff"), (4, "Nowhere to Run"), (3, "Duress"), (2, "Hero's Downfall"),
            (2, "Bitter Triumph"), (2, "Soulstone Sanctuary"), (2, "Demolition Field"), (20, "Swamp"),
        ],
        [(1, "Duress"), (2, "Withering Torment"), (3, "Pilfer"), (3, "Strategic Betrayal"), (3, "Stab"), (3, "Deadly Cover-Up")],
        {
            "keyCards": ["Unholy Annex // Ritual Chamber", "Unstoppable Slasher", "Bloodletter of Aclazotz", "Deep-Cavern Bat"],
            "roles": {
                "Duress": ["early_play"], "Deep-Cavern Bat": ["early_play", "engine"],
                "Preacher of the Schism": ["engine", "payoff"], "Unholy Annex // Ritual Chamber": ["engine", "payoff"],
                "Unstoppable Slasher": ["payoff", "finisher"], "Bloodletter of Aclazotz": ["finisher"],
                "Vein Ripper": ["finisher"],
                "Nowhere to Run": ["cheap_removal", "eot_instant"], "Shoot the Sheriff": ["cheap_removal", "eot_instant"],
                "Bitter Triumph": ["cheap_removal", "eot_instant"],
            },
            "playOrder": ["early_play", "cheap_removal", "engine", "payoff", "finisher"],
            "evalCardBonus": {"Unholy Annex // Ritual Chamber": 0.55, "Bloodletter of Aclazotz": 0.45, "Unstoppable Slasher": 0.45},
            "sideboard": {
                "vs_aggro": {"in": {"Deadly Cover-Up": 2, "Stab": 3}, "out": {"Duress": 3, "Hero's Downfall": 2}},
                "vs_control": {"in": {"Duress": 1, "Pilfer": 3}, "out": {"Nowhere to Run": 4}},
                "vs_graveyard": {"in": {"Strategic Betrayal": 3}, "out": {"Hero's Downfall": 2, "Duress": 1}},
            },
        },
    ),
    (
        "standard", "tier1-boros-auras", "Boros Auras", "meta", "aggro", "aggro",
        "Fast enchantment voltron backed by Sheltered by Ghosts",
        [
            (4, "Optimistic Scavenger"), (4, "Gremlin Tamer"), (4, "Emberheart Challenger"),
            (4, "Slickshot Show-Off"), (4, "Ethereal Armor"), (4, "Sheltered by Ghosts"),
            (4, "Shardmage's Rescue"), (4, "Feather of Flight"), (4, "Burst Lightning"),
            (2, "Lightning Helix"), (4, "Sunbillow Verge"), (4, "Inspiring Vantage"),
            (4, "Sacred Foundry"), (6, "Plains"), (4, "Mountain"),
        ],
        [(3, "Authority of the Consuls"), (3, "Get Lost"), (3, "Rest in Peace"), (3, "Elspeth's Smite"), (3, "Torch the Tower")],
        {
            "keyCards": ["Optimistic Scavenger", "Ethereal Armor", "Sheltered by Ghosts", "Shardmage's Rescue"],
            "roles": {
                "Optimistic Scavenger": ["early_play", "engine"], "Emberheart Challenger": ["early_play", "haste"],
                "Slickshot Show-Off": ["early_play", "payoff"], "Gremlin Tamer": ["engine", "payoff"],
                "Ethereal Armor": ["payoff", "prowess_trigger"], "Sheltered by Ghosts": ["cheap_removal", "payoff"],
                "Shardmage's Rescue": ["combat_trick"], "Burst Lightning": ["burn", "cheap_removal"],
            },
            "playOrder": ["early_play", "engine", "payoff", "burn"],
            "sideboard": {
                "vs_aggro": {"in": {"Authority of the Consuls": 3, "Elspeth's Smite": 2}, "out": {"Feather of Flight": 3, "Gremlin Tamer": 2}},
                "vs_control": {"in": {"Get Lost": 2}, "out": {"Burst Lightning": 2}},
                "vs_graveyard": {"in": {"Rest in Peace": 3}, "out": {"Feather of Flight": 3}},
            },
        },
    ),
    (
        "standard", "tier1-orzhov-control", "Orzhov Control", "meta", "control", "control",
        "Sweepers, token engines, and planeswalker inevitability",
        [
            (4, "Caretaker's Talent"), (3, "Enduring Innocence"), (3, "Beza, the Bounding Spring"),
            (2, "Elspeth, Storm Slayer"), (3, "Deep-Cavern Bat"), (4, "Get Lost"),
            (4, "Shoot the Sheriff"), (4, "Nowhere to Run"), (3, "Day of Judgment"),
            (3, "Duress"), (2, "Authority of the Consuls"), (4, "Bleachbone Verge"),
            (4, "Godless Shrine"), (4, "Concealed Courtyard"), (2, "Fountainport"),
            (6, "Plains"), (5, "Swamp"),
        ],
        [(3, "Rest in Peace"), (1, "Day of Judgment"), (1, "Duress"), (3, "Pilfer"), (3, "Strategic Betrayal"), (2, "Withering Torment"), (2, "Elspeth's Smite")],
        {
            "keyCards": ["Caretaker's Talent", "Day of Judgment", "Beza, the Bounding Spring", "Elspeth, Storm Slayer"],
            "roles": {
                "Caretaker's Talent": ["engine"], "Enduring Innocence": ["engine"],
                "Beza, the Bounding Spring": ["payoff"], "Elspeth, Storm Slayer": ["finisher", "engine"],
                "Day of Judgment": ["sweeper"], "Get Lost": ["cheap_removal", "eot_instant"],
                "Shoot the Sheriff": ["cheap_removal", "eot_instant"], "Nowhere to Run": ["cheap_removal", "eot_instant"],
            },
            "cardRules": [
                {"card": "Day of Judgment", "castOnlyIf": {"or": [{"netOppCreaturesAtLeast": 1}, {"oppPowerAtLeast": 5}, {"myLifeAtMost": 9}]}},
            ],
            "evalCardBonus": {"Caretaker's Talent": 0.55, "Enduring Innocence": 0.40},
            "sideboard": {
                "vs_aggro": {"in": {"Day of Judgment": 1, "Elspeth's Smite": 2}, "out": {"Duress": 3}},
                "vs_control": {"in": {"Duress": 1, "Pilfer": 3}, "out": {"Nowhere to Run": 4}},
                "vs_graveyard": {"in": {"Rest in Peace": 3}, "out": {"Authority of the Consuls": 2, "Nowhere to Run": 1}},
            },
        },
    ),
    (
        "standard", "tier1-mono-red-burn", "Mono-Red Burn", "meta", "burn", "burn",
        "Low-curve haste creatures and relentless direct burn",
        [
            (4, "Clockwork Percussionist"), (4, "Hired Claw"), (4, "Emberheart Challenger"),
            (4, "Slickshot Show-Off"), (4, "Razorkin Needlehead"), (2, "Sunspine Lynx"),
            (4, "Boltwave"), (4, "Burst Lightning"), (4, "Lightning Strike"),
            (4, "Shock"), (2, "Torch the Tower"), (20, "Mountain"),
        ],
        [(2, "Sunspine Lynx"), (2, "Torch the Tower"), (4, "Abrade"), (3, "Scorching Dragonfire"), (4, "Soul-Guide Lantern")],
        {
            "keyCards": ["Boltwave", "Slickshot Show-Off", "Emberheart Challenger", "Sunspine Lynx"],
            "roles": {
                "Clockwork Percussionist": ["early_play", "haste"], "Hired Claw": ["early_play"],
                "Emberheart Challenger": ["early_play", "haste"], "Slickshot Show-Off": ["early_play", "payoff"],
                "Razorkin Needlehead": ["early_play", "engine"], "Sunspine Lynx": ["finisher"],
                "Boltwave": ["burn", "prowess_trigger"], "Burst Lightning": ["burn", "prowess_trigger"],
                "Lightning Strike": ["burn", "prowess_trigger"], "Shock": ["burn", "prowess_trigger"],
            },
            "playOrder": ["early_play", "payoff", "prowess_trigger", "burn", "finisher"],
            "sideboard": {
                "vs_aggro": {"in": {"Torch the Tower": 2, "Abrade": 3}, "out": {"Boltwave": 3, "Sunspine Lynx": 2}},
                "vs_control": {"in": {"Sunspine Lynx": 2, "Scorching Dragonfire": 3}, "out": {"Shock": 3, "Torch the Tower": 2}},
                "vs_graveyard": {"in": {"Soul-Guide Lantern": 4}, "out": {"Shock": 2, "Torch the Tower": 2}},
            },
        },
    ),
    (
        "standard", "tier1-selesnya-tokens", "Selesnya Tokens", "meta", "midrange", "midrange",
        "Mana elves into Caretaker's Talent and Overlord swarms",
        [
            (4, "Llanowar Elves"), (4, "Enduring Innocence"), (4, "Caretaker's Talent"),
            (4, "Overlord of the Mistmoors"), (3, "Beza, the Bounding Spring"), (3, "Elspeth, Storm Slayer"),
            (4, "Get Lost"), (3, "Authority of the Consuls"), (3, "Sheltered by Ghosts"),
            (2, "Enduring Vitality"), (4, "Hushwood Verge"), (4, "Temple Garden"),
            (4, "Lush Portico"), (2, "Fountainport"), (7, "Plains"), (5, "Forest"),
        ],
        [(3, "Rest in Peace"), (3, "Keen-Eyed Curator"), (3, "Day of Judgment"), (3, "Elspeth's Smite"), (3, "Pick Your Poison")],
        {
            "keyCards": ["Caretaker's Talent", "Overlord of the Mistmoors", "Elspeth, Storm Slayer", "Llanowar Elves"],
            "roles": {
                "Llanowar Elves": ["mana_dork", "early_play"], "Enduring Vitality": ["mana_dork", "engine"],
                "Caretaker's Talent": ["engine"], "Enduring Innocence": ["engine"],
                "Overlord of the Mistmoors": ["finisher"], "Elspeth, Storm Slayer": ["finisher", "engine"],
                "Get Lost": ["cheap_removal", "eot_instant"],
            },
            "playOrder": ["mana_dork", "engine", "payoff", "finisher"],
            "sideboard": {
                "vs_aggro": {"in": {"Elspeth's Smite": 3, "Day of Judgment": 2}, "out": {"Overlord of the Mistmoors": 2, "Enduring Vitality": 2, "Caretaker's Talent": 1}},
                "vs_graveyard": {"in": {"Rest in Peace": 3, "Keen-Eyed Curator": 2}, "out": {"Authority of the Consuls": 3, "Sheltered by Ghosts": 2}},
            },
        },
    ),
    (
        "standard", "tier1-simic-tempo", "Simic Terror Tempo", "meta", "tempo", "tempo",
        "Cantrip velocity into cheap Tolarian Terrors and counters",
        [
            (4, "Tolarian Terror"), (4, "Eddymurk Crab"), (4, "Abhorrent Oculus"),
            (3, "Brineborn Cutthroat"), (4, "Opt"), (4, "Deduce"),
            (4, "Sleight of Hand"), (4, "Into the Flood Maw"), (4, "Phantom Interference"),
            (3, "Spell Pierce"), (2, "Stock Up"), (4, "Willowrush Verge"),
            (4, "Breeding Pool"), (4, "Botanical Sanctum"), (6, "Island"), (2, "Forest"),
        ],
        [(3, "Negate"), (3, "Disdainful Stroke"), (3, "Pick Your Poison"), (3, "Soul-Guide Lantern"), (3, "Unsummon")],
        {
            "keyCards": ["Tolarian Terror", "Eddymurk Crab", "Abhorrent Oculus", "Phantom Interference"],
            "roles": {
                "Opt": ["draw", "eot_instant"], "Deduce": ["draw", "eot_instant"],
                "Into the Flood Maw": ["cheap_removal", "eot_instant"],
                "Phantom Interference": ["counter"], "Spell Pierce": ["counter"],
                "Brineborn Cutthroat": ["early_play", "eot_instant"],
                "Abhorrent Oculus": ["engine", "finisher"], "Tolarian Terror": ["finisher"], "Eddymurk Crab": ["finisher", "eot_instant"],
            },
            "playOrder": ["early_play", "engine", "draw", "finisher"],
            "sideboard": {
                "vs_aggro": {"in": {"Unsummon": 3}, "out": {"Spell Pierce": 3}},
                "vs_control": {"in": {"Negate": 3, "Disdainful Stroke": 2}, "out": {"Into the Flood Maw": 4, "Eddymurk Crab": 1}},
                "vs_graveyard": {"in": {"Soul-Guide Lantern": 3}, "out": {"Spell Pierce": 3}},
            },
        },
    ),
    (
        "standard", "tier1-golgari-demons", "Golgari Demons", "meta", "midrange", "midrange",
        "Green ramp and Sentinel into Unholy Annex demons",
        [
            (4, "Llanowar Elves"), (4, "Deep-Cavern Bat"), (4, "Preacher of the Schism"),
            (4, "Unstoppable Slasher"), (3, "Sentinel of the Nameless City"), (3, "Bloodletter of Aclazotz"),
            (4, "Unholy Annex // Ritual Chamber"), (4, "Shoot the Sheriff"), (3, "Nowhere to Run"),
            (2, "Maelstrom Pulse"), (2, "Bitter Triumph"), (4, "Wastewood Verge"),
            (4, "Blooming Marsh"), (4, "Overgrown Tomb"), (6, "Swamp"), (5, "Forest"),
        ],
        [(4, "Duress"), (3, "Keen-Eyed Curator"), (3, "Strategic Betrayal"), (3, "Pick Your Poison"), (2, "Stab")],
        {
            "keyCards": ["Unholy Annex // Ritual Chamber", "Unstoppable Slasher", "Sentinel of the Nameless City", "Llanowar Elves"],
            "roles": {
                "Llanowar Elves": ["mana_dork", "early_play"], "Deep-Cavern Bat": ["early_play", "engine"],
                "Preacher of the Schism": ["engine", "payoff"], "Unstoppable Slasher": ["payoff"],
                "Unholy Annex // Ritual Chamber": ["engine", "payoff"], "Bloodletter of Aclazotz": ["finisher"],
                "Shoot the Sheriff": ["cheap_removal", "eot_instant"], "Nowhere to Run": ["cheap_removal", "eot_instant"],
            },
            "playOrder": ["mana_dork", "early_play", "engine", "payoff", "finisher"],
            "sideboard": {
                "vs_aggro": {"in": {"Stab": 2}, "out": {"Bitter Triumph": 2}},
                "vs_control": {"in": {"Duress": 4}, "out": {"Nowhere to Run": 3, "Maelstrom Pulse": 1}},
                "vs_graveyard": {"in": {"Keen-Eyed Curator": 3, "Strategic Betrayal": 2}, "out": {"Nowhere to Run": 3, "Bitter Triumph": 2}},
            },
        },
    ),
    (
        "standard", "tier1-jeskai-control", "Jeskai Control", "meta", "control", "control",
        "Counterspells, Lightning Helix stabilization, and sweepers",
        [
            (4, "No More Lies"), (3, "Three Steps Ahead"), (4, "Lightning Helix"),
            (3, "Get Lost"), (3, "Torch the Tower"), (3, "Day of Judgment"),
            (4, "Stock Up"), (3, "Consult the Star Charts"), (3, "Beza, the Bounding Spring"),
            (2, "Elspeth, Storm Slayer"), (2, "The Theorist, Jace Beleren"),
            (4, "Hallowed Fountain"), (4, "Steam Vents"), (4, "Sacred Foundry"),
            (4, "Floodfarm Verge"), (4, "Riverpyre Verge"), (3, "Island"), (2, "Plains"), (1, "Mountain"),
        ],
        [(2, "Rest in Peace"), (3, "Disdainful Stroke"), (3, "Negate"), (2, "Abrade"), (1, "Day of Judgment"), (2, "Authority of the Consuls"), (2, "Elspeth's Smite")],
        {
            "keyCards": ["No More Lies", "Lightning Helix", "Day of Judgment", "The Theorist, Jace Beleren"],
            "roles": {
                "No More Lies": ["counter"], "Three Steps Ahead": ["counter", "draw", "eot_instant"],
                "Lightning Helix": ["cheap_removal", "burn", "eot_instant"], "Get Lost": ["cheap_removal", "eot_instant"],
                "Day of Judgment": ["sweeper"], "Consult the Star Charts": ["draw", "eot_instant"],
                "Stock Up": ["draw"], "The Theorist, Jace Beleren": ["engine", "finisher"], "Elspeth, Storm Slayer": ["finisher"],
            },
            "cardRules": [
                {"card": "Three Steps Ahead", "holdForStep": "opp_end_step", "modePriority": [{"if": {"oppSpellOnStack": True}, "modes": [0]}, {"default": True, "modes": [2]}]},
                {"card": "Consult the Star Charts", "holdForStep": "opp_end_step", "unless": {"and": [{"myLandsAtMost": 3}, {"noLandInHand": True}]}},
                {"card": "Day of Judgment", "castOnlyIf": {"or": [{"netOppCreaturesAtLeast": 1}, {"oppPowerAtLeast": 5}, {"myLifeAtMost": 10}]}},
            ],
            "sideboard": {
                "vs_aggro": {"in": {"Day of Judgment": 1, "Authority of the Consuls": 2, "Elspeth's Smite": 2}, "out": {"Three Steps Ahead": 2, "Stock Up": 2, "Consult the Star Charts": 1}},
                "vs_control": {"in": {"Disdainful Stroke": 3, "Negate": 3}, "out": {"Day of Judgment": 3, "Torch the Tower": 3}},
                "vs_graveyard": {"in": {"Rest in Peace": 2}, "out": {"Torch the Tower": 2}},
            },
        },
    ),
    (
        "standard", "tier1-esper-midrange", "Esper Tempo", "meta", "tempo", "tempo",
        "Flash flyers, Kaito disruption, and versatile white-black removal",
        [
            (4, "Floodpits Drowner"), (4, "Spyglass Siren"), (4, "Deep-Cavern Bat"),
            (3, "Preacher of the Schism"), (3, "Enduring Curiosity"), (3, "Kaito, Bane of Nightmares"),
            (4, "No More Lies"), (4, "Shoot the Sheriff"), (3, "Get Lost"),
            (3, "Nowhere to Run"), (4, "Watery Grave"), (4, "Hallowed Fountain"),
            (4, "Godless Shrine"), (4, "Gloomlake Verge"), (4, "Floodfarm Verge"),
            (2, "Island"), (2, "Swamp"), (1, "Plains"),
        ],
        [(3, "Duress"), (3, "Negate"), (3, "Rest in Peace"), (3, "Disdainful Stroke"), (3, "Elspeth's Smite")],
        {
            "keyCards": ["Kaito, Bane of Nightmares", "Enduring Curiosity", "Floodpits Drowner", "No More Lies"],
            "roles": {
                "Spyglass Siren": ["early_play"], "Floodpits Drowner": ["early_play", "eot_instant", "cheap_removal"],
                "Deep-Cavern Bat": ["early_play", "engine"], "Preacher of the Schism": ["engine", "payoff"],
                "Enduring Curiosity": ["engine", "eot_instant"], "Kaito, Bane of Nightmares": ["engine", "finisher"],
                "No More Lies": ["counter"], "Shoot the Sheriff": ["cheap_removal", "eot_instant"], "Get Lost": ["cheap_removal", "eot_instant"],
            },
            "playOrder": ["early_play", "engine", "cheap_removal", "finisher"],
            "sideboard": {
                "vs_aggro": {"in": {"Elspeth's Smite": 3}, "out": {"No More Lies": 3}},
                "vs_control": {"in": {"Duress": 3, "Negate": 2}, "out": {"Nowhere to Run": 3, "Shoot the Sheriff": 2}},
                "vs_graveyard": {"in": {"Rest in Peace": 3}, "out": {"Nowhere to Run": 3}},
            },
        },
    ),
    (
        "standard", "tier1-gruul-prowess", "Gruul Prowess", "meta", "aggro", "aggro",
        "Explosive red prowess creatures accelerated by Llanowar Elves",
        [
            (4, "Llanowar Elves"), (4, "Clockwork Percussionist"), (4, "Hired Claw"),
            (4, "Emberheart Challenger"), (4, "Slickshot Show-Off"), (3, "Bristly Bill, Spine Sower"),
            (4, "Burst Lightning"), (4, "Lightning Strike"), (4, "Shock"),
            (3, "Hunter's Talent"), (4, "Thornspire Verge"), (4, "Stomping Ground"),
            (4, "Commercial District"), (6, "Mountain"), (4, "Forest"),
        ],
        [(3, "Abrade"), (3, "Pick Your Poison"), (3, "Keen-Eyed Curator"), (3, "Scorching Dragonfire"), (3, "Torch the Tower")],
        {
            "keyCards": ["Emberheart Challenger", "Slickshot Show-Off", "Bristly Bill, Spine Sower", "Burst Lightning"],
            "roles": {
                "Llanowar Elves": ["mana_dork", "early_play"], "Clockwork Percussionist": ["early_play", "haste"],
                "Hired Claw": ["early_play"], "Emberheart Challenger": ["early_play", "haste"],
                "Slickshot Show-Off": ["early_play", "payoff"], "Bristly Bill, Spine Sower": ["engine", "payoff"],
                "Burst Lightning": ["burn", "prowess_trigger"], "Lightning Strike": ["burn", "prowess_trigger"],
            },
            "playOrder": ["early_play", "mana_dork", "payoff", "burn"],
            "sideboard": {
                "vs_aggro": {"in": {"Torch the Tower": 3, "Abrade": 2}, "out": {"Hunter's Talent": 3, "Bristly Bill, Spine Sower": 2}},
                "vs_control": {"in": {"Scorching Dragonfire": 3}, "out": {"Shock": 3}},
                "vs_graveyard": {"in": {"Keen-Eyed Curator": 3}, "out": {"Shock": 3}},
            },
        },
    ),
    (
        "standard", "tier2-mono-white-tokens", "Mono-White Control", "tier2", "control", "control",
        "Caretaker's Talent value engine behind white sweepers",
        [
            (4, "Caretaker's Talent"), (4, "Enduring Innocence"), (4, "Beza, the Bounding Spring"),
            (3, "Elspeth, Storm Slayer"), (3, "Overlord of the Mistmoors"), (4, "Get Lost"),
            (4, "Day of Judgment"), (4, "Authority of the Consuls"), (4, "Elspeth's Smite"),
            (3, "Fountainport"), (2, "Demolition Field"), (21, "Plains"),
        ],
        [(4, "Rest in Peace"), (3, "Sheltered by Ghosts"), (4, "Soul-Guide Lantern"), (4, "Disenchant")],
        {"roles": {"Caretaker's Talent": ["engine"], "Day of Judgment": ["sweeper"], "Elspeth, Storm Slayer": ["finisher"]}},
    ),
    (
        "standard", "tier2-dimir-reanimator", "Dimir Reanimator", "tier2", "graveyard", "graveyard",
        "Self-mill and discard fueling Zombify into Valgavoth and Sire of Seven Deaths",
        [
            (4, "Zombify"), (4, "Valgavoth, Terror Eater"), (3, "Sire of Seven Deaths"),
            (4, "Kiora, the Rising Tide"), (4, "Overlord of the Balemurk"), (4, "Chart a Course"),
            (4, "Opt"), (4, "Shoot the Sheriff"), (4, "Nowhere to Run"),
            (2, "Duress"), (4, "Watery Grave"), (4, "Gloomlake Verge"),
            (4, "Undercity Sewers"), (6, "Swamp"), (5, "Island"),
        ],
        [(2, "Duress"), (3, "Negate"), (3, "Disdainful Stroke"), (4, "Bitter Triumph"), (3, "Pilfer")],
        {
            "keyCards": ["Zombify", "Valgavoth, Terror Eater", "Sire of Seven Deaths", "Overlord of the Balemurk"],
            "roles": {
                "Valgavoth, Terror Eater": ["reanimate_target", "finisher"], "Sire of Seven Deaths": ["reanimate_target", "finisher"],
                "Zombify": ["reanimator", "combo_piece"], "Kiora, the Rising Tide": ["enabler"],
                "Chart a Course": ["enabler", "draw"], "Overlord of the Balemurk": ["enabler", "payoff"],
            },
            "discardRolesFirst": ["reanimate_target"],
            "neverDiscardRoles": ["reanimator"],
            "graveyardRoleBonus": {"reanimate_target": 0.65},
            "cardRules": [{"card": "Zombify", "castOnlyIf": {"graveyardHasRole": "reanimate_target"}}],
        },
    ),
    (
        "standard", "tier2-rakdos-midrange", "Rakdos Demons", "tier2", "midrange", "midrange",
        "Red burn pressure paired with Unholy Annex demons",
        [
            (4, "Deep-Cavern Bat"), (4, "Preacher of the Schism"), (4, "Razorkin Needlehead"),
            (4, "Unstoppable Slasher"), (3, "Unholy Annex // Ritual Chamber"), (3, "Bloodletter of Aclazotz"),
            (4, "Burst Lightning"), (4, "Shoot the Sheriff"), (3, "Nowhere to Run"),
            (3, "Torch the Tower"), (4, "Blood Crypt"), (4, "Blazemire Verge"),
            (4, "Raucous Theater"), (7, "Swamp"), (5, "Mountain"),
        ],
        [(4, "Duress"), (3, "Abrade"), (3, "Strategic Betrayal"), (3, "Sunspine Lynx"), (2, "Hero's Downfall")],
        {"roles": {"Unholy Annex // Ritual Chamber": ["engine"], "Unstoppable Slasher": ["payoff"], "Bloodletter of Aclazotz": ["finisher"]}},
    ),
    (
        "standard", "tier2-azorius-enchantments", "Azorius Enchantments", "tier2", "tempo", "tempo",
        "Enchantment creatures drawing cards with Entity Tracker",
        [
            (4, "Optimistic Scavenger"), (4, "Inquisitive Glimmer"), (4, "Gremlin Tamer"),
            (4, "Entity Tracker"), (4, "Ethereal Armor"), (4, "Sheltered by Ghosts"),
            (4, "Shardmage's Rescue"), (4, "Feather of Flight"), (4, "Into the Flood Maw"),
            (2, "No More Lies"), (4, "Hallowed Fountain"), (4, "Floodfarm Verge"),
            (4, "Meticulous Archive"), (6, "Plains"), (4, "Island"),
        ],
        [(2, "No More Lies"), (3, "Negate"), (3, "Rest in Peace"), (4, "Authority of the Consuls"), (3, "Get Lost")],
        {"roles": {"Optimistic Scavenger": ["early_play", "engine"], "Entity Tracker": ["engine", "eot_instant"], "No More Lies": ["counter"]}},
    ),
    (
        "standard", "tier2-mono-green-elves", "Mono-Green Elves", "tier2", "tribal", "tribal",
        "Elvish mana acceleration snowballing with lords",
        [
            (4, "Llanowar Elves"), (4, "Elvish Archdruid"), (4, "Dwynen, Gilt-Leaf Daen"),
            (4, "Imperious Perfect"), (4, "Elvish Regrower"), (3, "Tyvar, the Pummeler"),
            (3, "Outcaster Trailblazer"), (4, "Bristly Bill, Spine Sower"), (4, "Hunter's Talent"),
            (4, "Enduring Vitality"), (2, "Sire of Seven Deaths"), (20, "Forest"),
        ],
        [(4, "Pick Your Poison"), (4, "Keen-Eyed Curator"), (4, "Pawpatch Formation"), (3, "Soul-Guide Lantern")],
        {"roles": {"Llanowar Elves": ["mana_dork", "early_play"], "Elvish Archdruid": ["mana_dork", "lord"], "Dwynen, Gilt-Leaf Daen": ["lord"], "Imperious Perfect": ["lord"]}},
    ),
    (
        "standard", "tier2-boros-convoke", "Boros Convoke", "tier2", "aggro", "aggro",
        "Go-wide token swarms into Imodane's Recruiter alpha strikes",
        [
            (4, "Novice Inspector"), (4, "Clockwork Percussionist"), (4, "Warden of the Inner Sky"),
            (4, "Resolute Reinforcements"), (4, "Imodane's Recruiter"), (4, "Warleader's Call"),
            (4, "Case of the Gateway Express"), (3, "Anim Pakal, Thousandth Moon"), (4, "Burst Lightning"),
            (3, "Lightning Helix"), (4, "Sacred Foundry"), (4, "Sunbillow Verge"),
            (4, "Inspiring Vantage"), (6, "Plains"), (4, "Mountain"),
        ],
        [(3, "Authority of the Consuls"), (3, "Get Lost"), (3, "Rest in Peace"), (3, "Abrade"), (3, "Elspeth's Smite")],
        {"roles": {"Novice Inspector": ["early_play", "fodder"], "Warleader's Call": ["lord", "engine"], "Imodane's Recruiter": ["finisher", "haste"]}},
    ),
    (
        "standard", "rogue-mono-blue-tempo", "Mono-Blue Tempo", "rogue", "tempo", "tempo",
        "Flash threats and cheap countermagic",
        [
            (4, "Spectral Sailor"), (4, "Brineborn Cutthroat"), (4, "Floodpits Drowner"),
            (3, "Malcolm, Alluring Scoundrel"), (4, "Eddymurk Crab"), (3, "Tolarian Terror"),
            (4, "Opt"), (4, "Deduce"), (4, "Into the Flood Maw"),
            (4, "Phantom Interference"), (2, "Negate"), (20, "Island"),
        ],
        [(2, "Negate"), (4, "Disdainful Stroke"), (4, "Essence Scatter"), (2, "Spell Pierce"), (3, "Unsummon")],
        {"roles": {"Spectral Sailor": ["early_play", "eot_instant"], "Floodpits Drowner": ["early_play", "eot_instant"], "Phantom Interference": ["counter"]}},
    ),
    (
        "standard", "rogue-orzhov-lifegain", "Orzhov Lifegain", "rogue", "tribal", "tribal",
        "Lifegain triggers growing Ajani's Pridemate and Angels",
        [
            (4, "Authority of the Consuls"), (4, "Ajani's Pridemate"), (4, "Youthful Valkyrie"),
            (4, "Giada, Font of Hope"), (4, "Deep-Cavern Bat"), (4, "Enduring Innocence"),
            (3, "Lyra Dawnbringer"), (4, "Sheltered by Ghosts"), (4, "Shoot the Sheriff"),
            (3, "Get Lost"), (4, "Godless Shrine"), (4, "Bleachbone Verge"),
            (4, "Concealed Courtyard"), (6, "Plains"), (4, "Swamp"),
        ],
        [(4, "Duress"), (4, "Rest in Peace"), (4, "Nowhere to Run"), (3, "Day of Judgment")],
        {"roles": {"Giada, Font of Hope": ["mana_dork", "lord"], "Enduring Innocence": ["engine"]}},
    ),
    (
        "standard", "rogue-mono-red-goblins", "Mono-Red Goblins", "rogue", "tribal", "tribal",
        "Goblin token swarm led by Krenko and Howlsquad Heavy",
        [
            (4, "Searslicer Goblin"), (4, "Fanatical Firebrand"), (4, "Dropkick Bomber"),
            (4, "Krenko, Mob Boss"), (4, "Howlsquad Heavy"), (4, "Hired Claw"),
            (4, "Goblin Surprise"), (4, "Burst Lightning"), (4, "Lightning Strike"),
            (4, "Shock"), (20, "Mountain"),
        ],
        [(4, "Abrade"), (4, "Torch the Tower"), (4, "Scorching Dragonfire"), (3, "Soul-Guide Lantern")],
        {"roles": {"Dropkick Bomber": ["lord", "engine"], "Krenko, Mob Boss": ["engine", "finisher"]}},
    ),
    (
        "standard", "rogue-simic-ramp", "Simic Overlord Ramp", "rogue", "ramp", "ramp",
        "Mana elves and Overlord of the Hauntwoods into massive finishers",
        [
            (4, "Llanowar Elves"), (4, "Enduring Vitality"), (4, "Overlord of the Hauntwoods"),
            (4, "Overlord of the Floodpits"), (3, "Sire of Seven Deaths"), (3, "Bristly Bill, Spine Sower"),
            (4, "Stock Up"), (4, "Into the Flood Maw"), (3, "Phantom Interference"),
            (3, "Kiora, the Rising Tide"), (4, "Breeding Pool"), (4, "Willowrush Verge"),
            (4, "Botanical Sanctum"), (7, "Forest"), (5, "Island"),
        ],
        [(4, "Negate"), (4, "Disdainful Stroke"), (4, "Pick Your Poison"), (3, "Keen-Eyed Curator")],
        {"roles": {"Llanowar Elves": ["mana_dork", "early_play"], "Overlord of the Hauntwoods": ["ramp", "finisher"], "Sire of Seven Deaths": ["finisher"]}},
    ),

    # ===================== PIONEER (+20 -> 42 total) =====================
    (
        "pioneer", "tier1-rakdos-midrange", "Rakdos Midrange", "meta", "midrange", "midrange",
        "Thoughtseize, Fable of the Mirror-Breaker, and Sheoldred",
        [
            (4, "Thoughtseize"), (4, "Fatal Push"), (4, "Bloodtithe Harvester"),
            (4, "Bonecrusher Giant"), (4, "Fable of the Mirror-Breaker"), (3, "Graveyard Trespasser"),
            (4, "Sheoldred, the Apocalypse"), (2, "Kroxa, Titan of Death's Hunger"), (3, "Dreadbore"),
            (2, "Kolaghan's Command"), (2, "Go for the Throat"), (4, "Blood Crypt"),
            (4, "Blackcleave Cliffs"), (4, "Blazemire Verge"), (2, "Mutavault"),
            (2, "Castle Locthwain"), (5, "Swamp"), (3, "Mountain"),
        ],
        [(3, "Duress"), (3, "Unlicensed Hearse"), (3, "Abrade"), (3, "Anger of the Gods"), (3, "Go Blank")],
        {
            "keyCards": ["Fable of the Mirror-Breaker", "Sheoldred, the Apocalypse", "Thoughtseize", "Bloodtithe Harvester"],
            "roles": {
                "Thoughtseize": ["early_play"], "Bloodtithe Harvester": ["early_play", "cheap_removal"],
                "Fable of the Mirror-Breaker": ["engine", "payoff"], "Bonecrusher Giant": ["cheap_removal", "payoff"],
                "Sheoldred, the Apocalypse": ["finisher", "engine"], "Fatal Push": ["cheap_removal", "eot_instant"],
            },
            "playOrder": ["early_play", "cheap_removal", "engine", "payoff", "finisher"],
            "evalCardBonus": {"Fable of the Mirror-Breaker": 0.60, "Sheoldred, the Apocalypse": 0.65},
            "sideboard": {
                "vs_aggro": {"in": {"Anger of the Gods": 3, "Abrade": 2}, "out": {"Thoughtseize": 3, "Kolaghan's Command": 2}},
                "vs_control": {"in": {"Duress": 3, "Go Blank": 3}, "out": {"Fatal Push": 4, "Go for the Throat": 2}},
                "vs_graveyard": {"in": {"Unlicensed Hearse": 3, "Go Blank": 2}, "out": {"Go for the Throat": 2, "Dreadbore": 2, "Kolaghan's Command": 1}},
            },
        },
    ),
    (
        "pioneer", "tier1-rakdos-sacrifice", "Rakdos Sacrifice", "meta", "sacrifice", "sacrifice",
        "Cat-Oven loop and Mayhem Devil triggers",
        [
            (4, "Cauldron Familiar"), (4, "Witch's Oven"), (4, "Mayhem Devil"),
            (4, "Voldaren Epicure"), (4, "Bloodtithe Harvester"), (4, "Deadly Dispute"),
            (4, "Claim the Firstborn"), (4, "Fatal Push"), (3, "Thoughtseize"),
            (3, "Oni-Cult Anvil"), (4, "Blood Crypt"), (4, "Blackcleave Cliffs"),
            (4, "Blazemire Verge"), (6, "Swamp"), (4, "Mountain"),
        ],
        [(3, "Duress"), (3, "Go Blank"), (3, "Unlicensed Hearse"), (3, "Abrade"), (3, "Anger of the Gods")],
        {
            "keyCards": ["Mayhem Devil", "Cauldron Familiar", "Witch's Oven", "Deadly Dispute"],
            "roles": {
                "Cauldron Familiar": ["fodder", "early_play"], "Voldaren Epicure": ["fodder", "early_play"],
                "Witch's Oven": ["sac_outlet", "early_play"], "Oni-Cult Anvil": ["sac_outlet", "engine"],
                "Mayhem Devil": ["payoff", "engine"], "Deadly Dispute": ["draw", "eot_instant"],
                "Fatal Push": ["cheap_removal", "eot_instant"],
            },
            "playOrder": ["early_play", "fodder", "sac_outlet", "engine", "payoff"],
            "evalCardBonus": {"Mayhem Devil": 0.65, "Witch's Oven": 0.40},
            "sideboard": {
                "vs_aggro": {"in": {"Anger of the Gods": 2, "Abrade": 2}, "out": {"Thoughtseize": 3, "Oni-Cult Anvil": 1}},
                "vs_control": {"in": {"Duress": 3, "Go Blank": 3}, "out": {"Claim the Firstborn": 4, "Fatal Push": 2}},
                "vs_graveyard": {"in": {"Unlicensed Hearse": 3, "Go Blank": 2}, "out": {"Claim the Firstborn": 4, "Oni-Cult Anvil": 1}},
            },
        },
    ),
    (
        "pioneer", "tier1-selesnya-angels", "Selesnya Angels", "meta", "tribal", "tribal",
        "Lifegain Angel snowball with Collected Company and Kayla's Reconstruction",
        [
            (4, "Bishop of Wings"), (4, "Giada, Font of Hope"), (4, "Youthful Valkyrie"),
            (4, "Righteous Valkyrie"), (4, "Resplendent Angel"), (4, "Skyclave Apparition"),
            (4, "Collected Company"), (3, "Kayla's Reconstruction"), (3, "Llanowar Elves"),
            (2, "Inspiring Overseer"), (4, "Temple Garden"), (4, "Razorverge Thicket"),
            (4, "Brushland"), (4, "Hushwood Verge"), (6, "Plains"), (2, "Forest"),
        ],
        [(3, "Rest in Peace"), (3, "Portable Hole"), (3, "Knight of Autumn"), (3, "Get Lost"), (3, "Damping Sphere")],
        {
            "keyCards": ["Righteous Valkyrie", "Collected Company", "Bishop of Wings", "Resplendent Angel"],
            "roles": {
                "Llanowar Elves": ["mana_dork", "early_play"], "Giada, Font of Hope": ["mana_dork", "lord"],
                "Bishop of Wings": ["engine", "early_play"], "Righteous Valkyrie": ["lord", "payoff"],
                "Resplendent Angel": ["payoff", "finisher"], "Collected Company": ["eot_instant", "payoff"],
            },
            "cardRules": [{"card": "Collected Company", "holdForStep": "opp_end_step", "unless": {"and": [{"notMyTurn": True}, {"oppCreaturesAtLeast": 1}]}}],
            "evalCardBonus": {"Righteous Valkyrie": 0.55, "Bishop of Wings": 0.45},
            "sideboard": {
                "vs_aggro": {"in": {"Portable Hole": 3}, "out": {"Kayla's Reconstruction": 3}},
                "vs_graveyard": {"in": {"Rest in Peace": 3}, "out": {"Inspiring Overseer": 2, "Skyclave Apparition": 1}},
            },
        },
    ),
    (
        "pioneer", "tier1-mono-green-devotion", "Mono-Green Devotion", "meta", "ramp", "ramp",
        "Nykthos mana engine into Cavalier of Thorns and Storm the Festival",
        [
            (4, "Llanowar Elves"), (4, "Elvish Mystic"), (4, "Wolfwillow Haven"),
            (4, "Kiora, Behemoth Beckoner"), (4, "Old-Growth Troll"), (4, "Cavalier of Thorns"),
            (4, "Outcaster Trailblazer"), (4, "Storm the Festival"), (3, "Polukranos Reborn"),
            (2, "Ghalta, Stampede Tyrant"), (4, "Nykthos, Shrine to Nyx"), (19, "Forest"),
        ],
        [(4, "Pick Your Poison"), (4, "Keen-Eyed Curator"), (4, "Scavenging Ooze"), (3, "Damping Sphere")],
        {
            "keyCards": ["Nykthos, Shrine to Nyx", "Kiora, Behemoth Beckoner", "Cavalier of Thorns", "Storm the Festival"],
            "roles": {
                "Llanowar Elves": ["mana_dork", "early_play"], "Elvish Mystic": ["mana_dork", "early_play"],
                "Wolfwillow Haven": ["ramp", "early_play"], "Kiora, Behemoth Beckoner": ["engine", "ramp"],
                "Old-Growth Troll": ["payoff"], "Cavalier of Thorns": ["payoff", "ramp"], "Storm the Festival": ["finisher"],
            },
            "playOrder": ["mana_dork", "ramp", "engine", "payoff", "finisher"],
            "evalCardBonus": {"Kiora, Behemoth Beckoner": 0.50, "Nykthos, Shrine to Nyx": 0.50},
            "sideboard": {
                "vs_graveyard": {"in": {"Keen-Eyed Curator": 4}, "out": {"Polukranos Reborn": 2, "Ghalta, Stampede Tyrant": 2}},
            },
        },
    ),
    (
        "pioneer", "tier1-boros-heroic", "Boros Heroic", "meta", "aggro", "aggro",
        "Heroic creatures scaling fast with pump and protection",
        [
            (4, "Favored Hoplite"), (4, "Illuminator Virtuoso"), (4, "Clever Lumimancer"),
            (4, "Monastery Swiftspear"), (4, "Homestead Courage"), (4, "Defiant Strike"),
            (4, "Gods Willing"), (4, "Loran's Escape"), (4, "Ancestral Anger"),
            (4, "Reckless Rage"), (4, "Sacred Foundry"), (4, "Inspiring Vantage"),
            (4, "Sunbillow Verge"), (5, "Plains"), (3, "Mountain"),
        ],
        [(3, "Portable Hole"), (3, "Rest in Peace"), (3, "Abrade"), (3, "Rending Volley"), (3, "Authority of the Consuls")],
        {
            "keyCards": ["Illuminator Virtuoso", "Favored Hoplite", "Ancestral Anger", "Gods Willing"],
            "roles": {
                "Favored Hoplite": ["early_play", "payoff"], "Illuminator Virtuoso": ["payoff"],
                "Clever Lumimancer": ["early_play"], "Monastery Swiftspear": ["early_play", "haste"],
                "Gods Willing": ["combat_trick"], "Loran's Escape": ["combat_trick"],
                "Ancestral Anger": ["combat_trick", "prowess_trigger"], "Reckless Rage": ["cheap_removal"],
            },
            "playOrder": ["early_play", "payoff", "prowess_trigger"],
            "sideboard": {
                "vs_aggro": {"in": {"Portable Hole": 3, "Authority of the Consuls": 2}, "out": {"Defiant Strike": 3, "Loran's Escape": 2}},
                "vs_graveyard": {"in": {"Rest in Peace": 3}, "out": {"Reckless Rage": 3}},
            },
        },
    ),
    (
        "pioneer", "tier1-boros-convoke", "Boros Convoke", "meta", "aggro", "aggro",
        "Explosive artifact tokens into Imodane's Recruiter finishes",
        [
            (4, "Thraben Inspector"), (4, "Novice Inspector"), (4, "Voldaren Epicure"),
            (4, "Gleeful Demolition"), (4, "Warden of the Inner Sky"), (4, "Imodane's Recruiter"),
            (4, "Warleader's Call"), (4, "Case of the Gateway Express"), (4, "Play with Fire"),
            (2, "Anim Pakal, Thousandth Moon"), (4, "Sacred Foundry"), (4, "Inspiring Vantage"),
            (4, "Sunbillow Verge"), (6, "Plains"), (4, "Mountain"),
        ],
        [(3, "Portable Hole"), (3, "Rest in Peace"), (3, "Abrade"), (3, "Authority of the Consuls"), (3, "Get Lost")],
        {"roles": {"Thraben Inspector": ["early_play", "fodder"], "Warleader's Call": ["lord", "engine"], "Imodane's Recruiter": ["finisher"]}},
    ),
    (
        "pioneer", "tier1-azorius-spirits", "Azorius Spirits", "meta", "tempo", "tempo",
        "Flash flying lords, Spell Queller, and Curious Obsession",
        [
            (4, "Mausoleum Wanderer"), (4, "Spectral Sailor"), (4, "Rattlechains"),
            (4, "Supreme Phantom"), (3, "Shacklegeist"), (4, "Spell Queller"),
            (3, "Empyrean Eagle"), (2, "Selfless Spirit"), (4, "Curious Obsession"),
            (4, "Lofty Denial"), (2, "Slip Out the Back"), (4, "Hallowed Fountain"),
            (4, "Seachrome Coast"), (4, "Floodfarm Verge"), (6, "Island"), (4, "Plains"),
        ],
        [(3, "Mystical Dispute"), (3, "Rest in Peace"), (3, "Portable Hole"), (3, "Dovin's Veto"), (3, "Get Lost")],
        {
            "keyCards": ["Spell Queller", "Supreme Phantom", "Curious Obsession", "Lofty Denial"],
            "roles": {
                "Mausoleum Wanderer": ["early_play"], "Rattlechains": ["eot_instant", "engine"],
                "Supreme Phantom": ["lord"], "Empyrean Eagle": ["lord"],
                "Spell Queller": ["counter", "eot_instant"], "Lofty Denial": ["counter"],
                "Slip Out the Back": ["combat_trick", "eot_instant"],
            },
            "sideboard": {
                "vs_aggro": {"in": {"Portable Hole": 3}, "out": {"Lofty Denial": 3}},
                "vs_control": {"in": {"Mystical Dispute": 3, "Dovin's Veto": 3}, "out": {"Shacklegeist": 4, "Selfless Spirit": 2}},
                "vs_graveyard": {"in": {"Rest in Peace": 3}, "out": {"Slip Out the Back": 3}},
            },
        },
    ),
    (
        "pioneer", "tier1-gruul-vehicles", "Gruul Vehicles", "meta", "midrange", "midrange",
        "Mana elves into Bonecrusher Giant, Esika's Chariot, and Embercleave",
        [
            (4, "Llanowar Elves"), (4, "Elvish Mystic"), (4, "Bonecrusher Giant"),
            (4, "Lovestruck Beast"), (4, "Reckless Stormseeker"), (4, "Esika's Chariot"),
            (3, "Migloz, Maze Crusher"), (3, "Questing Beast"), (2, "Embercleave"),
            (4, "Play with Fire"), (2, "Abrade"), (4, "Stomping Ground"),
            (4, "Copperline Gorge"), (4, "Thornspire Verge"), (6, "Forest"), (4, "Mountain"),
        ],
        [(2, "Abrade"), (3, "Rending Volley"), (3, "Pick Your Poison"), (3, "Scavenging Ooze"), (4, "Unlicensed Hearse")],
        {
            "keyCards": ["Esika's Chariot", "Reckless Stormseeker", "Bonecrusher Giant", "Embercleave"],
            "roles": {"Llanowar Elves": ["mana_dork", "early_play"], "Elvish Mystic": ["mana_dork", "early_play"], "Esika's Chariot": ["payoff", "engine"], "Embercleave": ["finisher"]},
            "playOrder": ["mana_dork", "early_play", "payoff", "finisher"],
        },
    ),
    (
        "pioneer", "tier1-dimir-control", "Dimir Control", "meta", "control", "control",
        "Black hand disruption paired with counters, Memory Deluge, and Shark Typhoon",
        [
            (4, "Thoughtseize"), (4, "Fatal Push"), (4, "Drown in the Loch"),
            (4, "Consider"), (3, "Cling to Dust"), (3, "Sinister Sabotage"),
            (3, "Memory Deluge"), (3, "Shark Typhoon"), (2, "Narset, Parter of Veils"),
            (3, "Sheoldred, the Apocalypse"), (2, "Go for the Throat"), (4, "Watery Grave"),
            (4, "Darkslick Shores"), (4, "Gloomlake Verge"), (2, "Castle Locthwain"),
            (6, "Island"), (5, "Swamp"),
        ],
        [(3, "Duress"), (3, "Mystical Dispute"), (3, "Aether Gust"), (3, "Go Blank"), (3, "Unlicensed Hearse")],
        {
            "keyCards": ["Memory Deluge", "Shark Typhoon", "Drown in the Loch", "Sheoldred, the Apocalypse"],
            "roles": {
                "Drown in the Loch": ["counter", "cheap_removal", "eot_instant"],
                "Sinister Sabotage": ["counter"], "Memory Deluge": ["draw", "eot_instant"],
                "Fatal Push": ["cheap_removal", "eot_instant"], "Shark Typhoon": ["finisher", "eot_instant"],
                "Sheoldred, the Apocalypse": ["finisher", "engine"],
            },
            "cardRules": [{"card": "Memory Deluge", "holdForStep": "opp_end_step"}],
            "sideboard": {
                "vs_control": {"in": {"Duress": 3, "Mystical Dispute": 3}, "out": {"Fatal Push": 4, "Go for the Throat": 2}},
                "vs_graveyard": {"in": {"Unlicensed Hearse": 3, "Go Blank": 2}, "out": {"Narset, Parter of Veils": 2, "Go for the Throat": 2, "Consider": 1}},
            },
        },
    ),
    (
        "pioneer", "tier1-niv-to-light", "Five-Color Niv-to-Light", "meta", "control", "control",
        "Bring to Light toolbox and Niv-Mizzet Reborn value engine",
        [
            (4, "Niv-Mizzet Reborn"), (4, "Bring to Light"), (3, "Omnath, Locus of Creation"),
            (4, "Vanishing Verse"), (3, "Abrupt Decay"), (3, "Lightning Helix"),
            (3, "Dreadbore"), (2, "Kolaghan's Command"), (2, "Supreme Verdict"),
            (4, "Growth Spiral"), (2, "Fable of the Mirror-Breaker"),
            (4, "Fabled Passage"), (3, "Hallowed Fountain"), (3, "Watery Grave"),
            (3, "Blood Crypt"), (3, "Stomping Ground"), (3, "Temple Garden"),
            (2, "Breeding Pool"), (1, "Plains"), (1, "Island"), (1, "Swamp"), (1, "Mountain"), (1, "Forest"),
        ],
        [(3, "Thoughtseize"), (3, "Dovin's Veto"), (3, "Rest in Peace"), (3, "Knight of Autumn"), (3, "Unlicensed Hearse")],
        {
            "keyCards": ["Niv-Mizzet Reborn", "Bring to Light", "Omnath, Locus of Creation", "Vanishing Verse"],
            "roles": {"Growth Spiral": ["ramp", "eot_instant"], "Supreme Verdict": ["sweeper"], "Niv-Mizzet Reborn": ["finisher", "engine"], "Omnath, Locus of Creation": ["engine", "payoff"]},
        },
    ),
    (
        "pioneer", "tier2-dimir-rogues", "Dimir Rogues", "tier2", "tempo", "tempo",
        "Flash Rogues enabling Drown in the Loch and Into the Story",
        [
            (4, "Thieves' Guild Enforcer"), (4, "Soaring Thought-Thief"), (4, "Faerie Mastermind"),
            (3, "Nighthawk Scavenger"), (3, "Brazen Borrower"), (4, "Drown in the Loch"),
            (4, "Fatal Push"), (4, "Thoughtseize"), (4, "Into the Story"),
            (2, "Cling to Dust"), (4, "Watery Grave"), (4, "Darkslick Shores"),
            (4, "Gloomlake Verge"), (6, "Island"), (6, "Swamp"),
        ],
        [(3, "Mystical Dispute"), (3, "Duress"), (3, "Aether Gust"), (3, "Go Blank"), (3, "Unlicensed Hearse")],
        {"roles": {"Thieves' Guild Enforcer": ["early_play", "eot_instant"], "Soaring Thought-Thief": ["lord", "eot_instant"], "Drown in the Loch": ["counter", "cheap_removal"], "Into the Story": ["draw", "eot_instant"]}},
    ),
    (
        "pioneer", "tier2-mono-black-devotion", "Mono-Black Devotion", "tier2", "midrange", "midrange",
        "Black devotion permanents draining out with Gray Merchant",
        [
            (4, "Thoughtseize"), (4, "Fatal Push"), (4, "Gifted Aetherborn"),
            (4, "Nighthawk Scavenger"), (3, "Ayara, First of Locthwain"), (4, "Murderous Rider"),
            (3, "Phyrexian Arena"), (4, "Invoke Despair"), (4, "Gray Merchant of Asphodel"),
            (2, "Sheoldred, the Apocalypse"), (4, "Castle Locthwain"), (20, "Swamp"),
        ],
        [(4, "Duress"), (4, "Go Blank"), (4, "Unlicensed Hearse"), (3, "Feed the Swarm")],
        {"roles": {"Phyrexian Arena": ["engine"], "Gray Merchant of Asphodel": ["finisher"], "Sheoldred, the Apocalypse": ["finisher", "engine"]}},
    ),
    (
        "pioneer", "tier2-simic-flash", "Simic Flash", "tier2", "tempo", "tempo",
        "Plays almost entirely on the opponent's turn with Nightpack Ambusher",
        [
            (4, "Spectral Sailor"), (4, "Brineborn Cutthroat"), (4, "Wildborn Preserver"),
            (4, "Brazen Borrower"), (4, "Frilled Mystic"), (4, "Nightpack Ambusher"),
            (4, "Growth Spiral"), (4, "Quench"), (4, "Sinister Sabotage"),
            (2, "Shark Typhoon"), (4, "Breeding Pool"), (4, "Botanical Sanctum"),
            (4, "Willowrush Verge"), (6, "Island"), (4, "Forest"),
        ],
        [(4, "Mystical Dispute"), (4, "Aether Gust"), (4, "Pick Your Poison"), (3, "Unlicensed Hearse")],
        {"roles": {"Nightpack Ambusher": ["eot_instant", "finisher"], "Frilled Mystic": ["counter", "eot_instant"], "Sinister Sabotage": ["counter"], "Quench": ["counter"]}},
    ),
    (
        "pioneer", "tier2-izzet-control", "Izzet Control", "tier2", "control", "control",
        "Efficient burn removal, counters, and Shark Typhoon",
        [
            (4, "Consider"), (4, "Opt"), (4, "Deduce"),
            (4, "Play with Fire"), (3, "Abrade"), (3, "Anger of the Gods"),
            (4, "Sinister Sabotage"), (3, "Memory Deluge"), (3, "Shark Typhoon"),
            (3, "Bonecrusher Giant"), (2, "Narset, Parter of Veils"),
            (4, "Steam Vents"), (4, "Spirebluff Canal"), (4, "Riverpyre Verge"),
            (6, "Island"), (5, "Mountain"),
        ],
        [(4, "Mystical Dispute"), (4, "Aether Gust"), (3, "Fry"), (4, "Unlicensed Hearse")],
        {"roles": {"Sinister Sabotage": ["counter"], "Anger of the Gods": ["sweeper"], "Memory Deluge": ["draw", "eot_instant"], "Shark Typhoon": ["finisher", "eot_instant"]}},
    ),
    (
        "pioneer", "tier2-orzhov-humans", "Orzhov Humans", "tier2", "tribal", "tribal",
        "Taxing white Humans backed by Thoughtseize and Fatal Push",
        [
            (4, "Hopeful Initiate"), (4, "Thalia, Guardian of Thraben"), (4, "Thalia's Lieutenant"),
            (4, "Deep-Cavern Bat"), (4, "Brutal Cathar"), (4, "Adeline, Resplendent Cathar"),
            (3, "Anointed Peacekeeper"), (4, "Thoughtseize"), (4, "Fatal Push"),
            (3, "Portable Hole"), (4, "Godless Shrine"), (4, "Concealed Courtyard"),
            (4, "Bleachbone Verge"), (2, "Mutavault"), (5, "Plains"), (3, "Swamp"),
        ],
        [(3, "Duress"), (3, "Rest in Peace"), (3, "Get Lost"), (3, "Go Blank"), (3, "Authority of the Consuls")],
        {"roles": {"Thalia, Guardian of Thraben": ["hate_piece", "early_play"], "Thalia's Lieutenant": ["lord", "payoff"], "Adeline, Resplendent Cathar": ["finisher"]}},
    ),
    (
        "pioneer", "tier2-golgari-elves", "Golgari Elves", "tier2", "tribal", "tribal",
        "Collected Company Elves finishing with Shaman of the Pack",
        [
            (4, "Llanowar Elves"), (4, "Elvish Mystic"), (4, "Elvish Clancaller"),
            (4, "Elvish Warmaster"), (4, "Leaf-Crowned Visionary"), (4, "Elvish Archdruid"),
            (4, "Shaman of the Pack"), (4, "Collected Company"), (4, "Chord of Calling"),
            (4, "Fatal Push"), (4, "Overgrown Tomb"), (4, "Blooming Marsh"),
            (4, "Wastewood Verge"), (6, "Forest"), (2, "Swamp"),
        ],
        [(4, "Thoughtseize"), (4, "Keen-Eyed Curator"), (4, "Pick Your Poison"), (3, "Abrupt Decay")],
        {"roles": {"Llanowar Elves": ["mana_dork", "early_play"], "Elvish Mystic": ["mana_dork", "early_play"], "Shaman of the Pack": ["finisher"], "Collected Company": ["eot_instant", "payoff"]}},
    ),
    (
        "pioneer", "tier2-abzan-midrange", "Abzan Midrange", "tier2", "midrange", "midrange",
        "Three-color attrition with Vanishing Verse, Glissa, and Sheoldred",
        [
            (4, "Thoughtseize"), (4, "Fatal Push"), (4, "Vanishing Verse"),
            (3, "Abrupt Decay"), (4, "Skyclave Apparition"), (4, "Glissa Sunslayer"),
            (4, "Sentinel of the Nameless City"), (3, "Sheoldred, the Apocalypse"), (3, "Beza, the Bounding Spring"),
            (3, "Deep-Cavern Bat"), (4, "Temple Garden"), (4, "Overgrown Tomb"),
            (4, "Godless Shrine"), (4, "Blooming Marsh"), (4, "Concealed Courtyard"),
            (2, "Plains"), (1, "Swamp"), (1, "Forest"),
        ],
        [(3, "Duress"), (3, "Rest in Peace"), (3, "Knight of Autumn"), (3, "Go Blank"), (3, "Unlicensed Hearse")],
        {"roles": {"Glissa Sunslayer": ["engine", "payoff"], "Sheoldred, the Apocalypse": ["finisher", "engine"]}},
    ),
    (
        "pioneer", "rogue-dimir-mill", "Dimir Mill", "rogue", "combo", "combo",
        "Ruin Crab and Tasha's Hideous Laughter library attack",
        [
            (4, "Ruin Crab"), (4, "Maddening Cacophony"), (4, "Tasha's Hideous Laughter"),
            (4, "Jace, the Perfected Mind"), (4, "Drown in the Loch"), (4, "Fatal Push"),
            (4, "Into the Story"), (4, "Consider"), (4, "Cling to Dust"),
            (4, "Fabled Passage"), (4, "Watery Grave"), (4, "Darkslick Shores"),
            (4, "Gloomlake Verge"), (5, "Island"), (3, "Swamp"),
        ],
        [(4, "Thoughtseize"), (4, "Mystical Dispute"), (4, "Aether Gust"), (3, "Unlicensed Hearse")],
        {"roles": {"Ruin Crab": ["engine", "early_play"], "Drown in the Loch": ["counter", "cheap_removal"], "Jace, the Perfected Mind": ["finisher"]}},
    ),
    (
        "pioneer", "rogue-izzet-ensoul", "Izzet Ensoul Artifact", "rogue", "aggro", "aggro",
        "5/5 Darksteel Citadels and Shrapnel Blast reach",
        [
            (4, "Ornithopter"), (4, "Gingerbrute"), (4, "Springleaf Drum"),
            (4, "Ensoul Artifact"), (4, "Patchwork Automaton"), (4, "Steel Overseer"),
            (4, "Shrapnel Blast"), (4, "Stubborn Denial"), (4, "Play with Fire"),
            (2, "Shadowspear"), (4, "Darksteel Citadel"), (4, "Steam Vents"),
            (4, "Spirebluff Canal"), (4, "Riverpyre Verge"), (3, "Island"), (3, "Mountain"),
        ],
        [(4, "Abrade"), (4, "Mystical Dispute"), (4, "Unlicensed Hearse"), (3, "Fry")],
        {"roles": {"Ensoul Artifact": ["payoff"], "Shrapnel Blast": ["burn"], "Stubborn Denial": ["counter"]}},
    ),
    (
        "pioneer", "rogue-mono-white-lifegain", "Mono-White Lifegain", "rogue", "tribal", "tribal",
        "Soul sisters fueling Voice of the Blessed and Angels",
        [
            (4, "Lunarch Veteran"), (4, "Authority of the Consuls"), (4, "Ajani's Pridemate"),
            (4, "Voice of the Blessed"), (4, "Bishop of Wings"), (4, "Righteous Valkyrie"),
            (4, "Resplendent Angel"), (4, "Skyclave Apparition"), (4, "Portable Hole"),
            (2, "Lyra Dawnbringer"), (22, "Plains"),
        ],
        [(4, "Rest in Peace"), (4, "Get Lost"), (4, "Damping Sphere"), (3, "Day of Judgment")],
        {"roles": {"Bishop of Wings": ["engine"], "Righteous Valkyrie": ["lord", "payoff"]}},
    ),

    # ===================== MODERN (+19 -> 30 total) =====================
    (
        "modern", "tier1-azorius-control", "Azorius Control", "meta", "control", "control",
        "Teferi, Solitude, and Force of Negation control shell",
        [
            (4, "Path to Exile"), (4, "Prismatic Ending"), (3, "March of Otherworldly Light"),
            (4, "Force of Negation"), (3, "Spell Snare"), (2, "Dovin's Veto"),
            (3, "Supreme Verdict"), (4, "Teferi, Time Raveler"), (2, "Teferi, Hero of Dominaria"),
            (2, "The Wandering Emperor"), (4, "Solitude"), (2, "Shark Typhoon"),
            (4, "Hallowed Fountain"), (4, "Seachrome Coast"), (4, "Floodfarm Verge"),
            (2, "Demolition Field"), (5, "Island"), (4, "Plains"),
        ],
        [(2, "Dovin's Veto"), (3, "Rest in Peace"), (3, "Mystical Dispute"), (3, "Wear // Tear"), (1, "Supreme Verdict"), (3, "Portable Hole")],
        {
            "keyCards": ["Teferi, Time Raveler", "Solitude", "Force of Negation", "Supreme Verdict"],
            "roles": {
                "Force of Negation": ["counter"], "Spell Snare": ["counter"], "Dovin's Veto": ["counter"],
                "Supreme Verdict": ["sweeper"], "The Wandering Emperor": ["eot_instant", "cheap_removal", "engine"],
                "Teferi, Time Raveler": ["engine"], "Teferi, Hero of Dominaria": ["finisher", "engine"],
                "Solitude": ["cheap_removal", "eot_instant"], "Shark Typhoon": ["finisher", "eot_instant"],
            },
            "cardRules": [
                {"card": "The Wandering Emperor", "holdForStep": "combat_attackers", "unless": {"and": [{"notMyTurn": True}, {"step": "EndTurn"}]}},
                {"card": "Supreme Verdict", "castOnlyIf": {"or": [{"netOppCreaturesAtLeast": 1}, {"oppPowerAtLeast": 5}, {"myLifeAtMost": 10}]}},
            ],
            "sideboard": {
                "vs_aggro": {"in": {"Supreme Verdict": 1, "Portable Hole": 3}, "out": {"Force of Negation": 2, "Dovin's Veto": 2}},
                "vs_control": {"in": {"Dovin's Veto": 2, "Mystical Dispute": 3}, "out": {"Supreme Verdict": 3, "Path to Exile": 2}},
                "vs_graveyard": {"in": {"Rest in Peace": 3}, "out": {"Spell Snare": 3}},
            },
        },
    ),
    (
        "modern", "tier1-jund-midrange", "Jund Midrange", "meta", "midrange", "midrange",
        "Classic Tarmogoyf, Liliana of the Veil, and Kolaghan's Command attrition",
        [
            (4, "Thoughtseize"), (4, "Fatal Push"), (4, "Lightning Bolt"),
            (3, "Abrupt Decay"), (2, "Assassin's Trophy"), (4, "Tarmogoyf"),
            (4, "Dark Confidant"), (3, "Scavenging Ooze"), (3, "Liliana of the Veil"),
            (3, "Kolaghan's Command"), (3, "Fable of the Mirror-Breaker"), (2, "Kroxa, Titan of Death's Hunger"),
            (4, "Blood Crypt"), (4, "Overgrown Tomb"), (3, "Stomping Ground"),
            (4, "Blackcleave Cliffs"), (4, "Blooming Marsh"), (1, "Swamp"), (1, "Forest"),
        ],
        [(3, "Duress"), (3, "Leyline of the Void"), (3, "Abrade"), (3, "Anger of the Gods"), (3, "Pick Your Poison")],
        {
            "keyCards": ["Tarmogoyf", "Liliana of the Veil", "Kolaghan's Command", "Dark Confidant"],
            "roles": {
                "Thoughtseize": ["early_play"], "Dark Confidant": ["engine", "early_play"],
                "Tarmogoyf": ["payoff"], "Liliana of the Veil": ["engine"],
                "Fable of the Mirror-Breaker": ["engine", "payoff"], "Lightning Bolt": ["burn", "cheap_removal"],
            },
            "playOrder": ["early_play", "cheap_removal", "engine", "payoff"],
            "evalCardBonus": {"Liliana of the Veil": 0.55, "Fable of the Mirror-Breaker": 0.55},
            "sideboard": {
                "vs_aggro": {"in": {"Anger of the Gods": 3, "Abrade": 2}, "out": {"Thoughtseize": 3, "Dark Confidant": 2}},
                "vs_control": {"in": {"Duress": 3}, "out": {"Fatal Push": 3}},
                "vs_graveyard": {"in": {"Leyline of the Void": 3}, "out": {"Abrupt Decay": 3}},
            },
        },
    ),
    (
        "modern", "tier1-dimir-tempo", "Dimir Frog Tempo", "meta", "tempo", "tempo",
        "Psychic Frog card advantage protected by Force of Negation",
        [
            (4, "Psychic Frog"), (4, "Faerie Mastermind"), (4, "Brazen Borrower"),
            (3, "Sheoldred, the Apocalypse"), (4, "Fatal Push"), (4, "Thoughtseize"),
            (4, "Drown in the Loch"), (4, "Force of Negation"), (3, "Spell Snare"),
            (4, "Consider"), (2, "Opt"), (4, "Watery Grave"),
            (4, "Darkslick Shores"), (4, "Gloomlake Verge"), (5, "Island"), (3, "Swamp"),
        ],
        [(3, "Mystical Dispute"), (3, "Duress"), (3, "Leyline of the Void"), (3, "Unlicensed Hearse"), (3, "Go Blank")],
        {
            "keyCards": ["Psychic Frog", "Force of Negation", "Drown in the Loch", "Fatal Push"],
            "roles": {
                "Psychic Frog": ["early_play", "engine", "payoff"], "Faerie Mastermind": ["early_play", "eot_instant"],
                "Force of Negation": ["counter"], "Spell Snare": ["counter"], "Drown in the Loch": ["counter", "cheap_removal"],
                "Fatal Push": ["cheap_removal", "eot_instant"],
            },
            "evalCardBonus": {"Psychic Frog": 0.65},
            "sideboard": {
                "vs_control": {"in": {"Mystical Dispute": 3, "Duress": 3}, "out": {"Fatal Push": 4, "Spell Snare": 2}},
                "vs_graveyard": {"in": {"Leyline of the Void": 3, "Unlicensed Hearse": 2}, "out": {"Spell Snare": 3, "Opt": 2}},
            },
        },
    ),
    (
        "modern", "tier1-selesnya-company", "Selesnya Hatebears", "meta", "midrange", "midrange",
        "Taxing creatures and Collected Company value",
        [
            (4, "Llanowar Elves"), (4, "Elvish Mystic"), (4, "Thalia, Guardian of Thraben"),
            (4, "Archon of Emeria"), (4, "Skyclave Apparition"), (3, "Knight of Autumn"),
            (3, "Scavenging Ooze"), (3, "Tireless Tracker"), (4, "Collected Company"),
            (4, "Path to Exile"), (2, "Selfless Spirit"), (4, "Temple Garden"),
            (4, "Razorverge Thicket"), (4, "Brushland"), (4, "Hushwood Verge"),
            (3, "Plains"), (2, "Forest"),
        ],
        [(3, "Rest in Peace"), (3, "Damping Sphere"), (3, "Portable Hole"), (3, "Pick Your Poison"), (3, "Get Lost")],
        {
            "keyCards": ["Collected Company", "Archon of Emeria", "Skyclave Apparition", "Thalia, Guardian of Thraben"],
            "roles": {"Llanowar Elves": ["mana_dork", "early_play"], "Elvish Mystic": ["mana_dork", "early_play"], "Collected Company": ["eot_instant", "payoff"]},
            "cardRules": [{"card": "Collected Company", "holdForStep": "opp_end_step"}],
        },
    ),
    (
        "modern", "tier1-rakdos-sacrifice", "Rakdos Sacrifice", "meta", "sacrifice", "sacrifice",
        "Cauldron Familiar, Witch's Oven, and Mayhem Devil burn",
        [
            (4, "Cauldron Familiar"), (4, "Witch's Oven"), (4, "Mayhem Devil"),
            (4, "Voldaren Epicure"), (4, "Deadly Dispute"), (4, "Village Rites"),
            (4, "Fatal Push"), (4, "Lightning Bolt"), (3, "Thoughtseize"),
            (3, "Fable of the Mirror-Breaker"), (2, "Kroxa, Titan of Death's Hunger"),
            (4, "Blood Crypt"), (4, "Blackcleave Cliffs"), (4, "Blazemire Verge"),
            (5, "Swamp"), (3, "Mountain"),
        ],
        [(3, "Duress"), (3, "Leyline of the Void"), (3, "Abrade"), (3, "Kolaghan's Command"), (3, "Anger of the Gods")],
        {"roles": {"Cauldron Familiar": ["fodder", "early_play"], "Witch's Oven": ["sac_outlet", "early_play"], "Mayhem Devil": ["payoff", "engine"]}},
    ),
    (
        "modern", "tier1-esper-control", "Esper Blink Control", "meta", "control", "control",
        "Solitude + Ephemerate loops behind Esper countermagic",
        [
            (4, "Solitude"), (4, "Ephemerate"), (4, "Fatal Push"),
            (4, "Path to Exile"), (3, "Prismatic Ending"), (4, "Force of Negation"),
            (2, "Dovin's Veto"), (3, "Teferi, Time Raveler"), (3, "Supreme Verdict"),
            (3, "Memory Deluge"), (2, "Shark Typhoon"), (4, "Hallowed Fountain"),
            (4, "Watery Grave"), (4, "Godless Shrine"), (4, "Floodfarm Verge"),
            (4, "Gloomlake Verge"), (2, "Island"), (1, "Plains"), (1, "Swamp"),
        ],
        [(2, "Dovin's Veto"), (3, "Rest in Peace"), (3, "Thoughtseize"), (3, "Mystical Dispute"), (4, "Wear // Tear")],
        {
            "keyCards": ["Solitude", "Ephemerate", "Teferi, Time Raveler", "Supreme Verdict"],
            "roles": {"Force of Negation": ["counter"], "Dovin's Veto": ["counter"], "Supreme Verdict": ["sweeper"], "Memory Deluge": ["draw", "eot_instant"]},
            "cardRules": [{"card": "Memory Deluge", "holdForStep": "opp_end_step"}],
        },
    ),
    (
        "modern", "tier1-jeskai-control", "Jeskai Control", "meta", "control", "control",
        "Bolt-Helix control with Expressive Iteration and Teferi",
        [
            (4, "Lightning Bolt"), (4, "Lightning Helix"), (4, "Path to Exile"),
            (3, "Prismatic Ending"), (4, "Force of Negation"), (3, "Spell Snare"),
            (4, "Expressive Iteration"), (4, "Teferi, Time Raveler"), (3, "Supreme Verdict"),
            (2, "The Wandering Emperor"), (2, "Shark Typhoon"), (4, "Hallowed Fountain"),
            (4, "Steam Vents"), (4, "Sacred Foundry"), (4, "Floodfarm Verge"),
            (3, "Riverpyre Verge"), (2, "Island"), (1, "Plains"), (1, "Mountain"),
        ],
        [(3, "Wear // Tear"), (3, "Rest in Peace"), (3, "Dovin's Veto"), (3, "Mystical Dispute"), (3, "Abrade")],
        {
            "roles": {"Force of Negation": ["counter"], "Spell Snare": ["counter"], "Supreme Verdict": ["sweeper"], "The Wandering Emperor": ["eot_instant", "engine"]},
            "cardRules": [{"card": "The Wandering Emperor", "holdForStep": "combat_attackers"}],
        },
    ),
    (
        "modern", "tier1-boros-aggro", "Boros Ragavan Aggro", "meta", "aggro", "aggro",
        "Ragavan and hasty beaters backed by Lightning Bolt and Boros Charm",
        [
            (4, "Ragavan, Nimble Pilferer"), (4, "Goblin Guide"), (4, "Monastery Swiftspear"),
            (4, "Slickshot Show-Off"), (4, "Eidolon of the Great Revel"), (4, "Lightning Bolt"),
            (4, "Lightning Helix"), (4, "Boros Charm"), (4, "Path to Exile"),
            (4, "Lava Spike"), (4, "Sacred Foundry"), (4, "Inspiring Vantage"),
            (4, "Sunbillow Verge"), (5, "Mountain"), (3, "Plains"),
        ],
        [(3, "Wear // Tear"), (3, "Rest in Peace"), (3, "Searing Blaze"), (3, "Deflecting Palm"), (3, "Portable Hole")],
        {"roles": {"Ragavan, Nimble Pilferer": ["early_play", "engine"], "Goblin Guide": ["early_play", "haste"], "Lightning Bolt": ["burn"]}},
    ),
    (
        "modern", "tier1-izzet-phoenix", "Izzet Phoenix", "meta", "graveyard", "graveyard",
        "Cantrip chains resurrecting Arclight Phoenixes",
        [
            (4, "Arclight Phoenix"), (4, "Dragon's Rage Channeler"), (4, "Ledger Shredder"),
            (4, "Monastery Swiftspear"), (4, "Lightning Bolt"), (4, "Consider"),
            (4, "Opt"), (4, "Sleight of Hand"), (4, "Expressive Iteration"),
            (4, "Chart a Course"), (4, "Steam Vents"), (4, "Spirebluff Canal"),
            (4, "Riverpyre Verge"), (5, "Island"), (3, "Mountain"),
        ],
        [(3, "Abrade"), (3, "Mystical Dispute"), (3, "Force of Negation"), (3, "Unlicensed Hearse"), (3, "Anger of the Gods")],
        {
            "keyCards": ["Arclight Phoenix", "Dragon's Rage Channeler", "Ledger Shredder", "Expressive Iteration"],
            "roles": {"Arclight Phoenix": ["reanimate_target", "payoff"], "Ledger Shredder": ["engine", "enabler"], "Chart a Course": ["enabler", "draw"]},
            "discardRolesFirst": ["reanimate_target"],
            "graveyardRoleBonus": {"reanimate_target": 0.50},
        },
    ),
    (
        "modern", "tier2-mardu-pyromancer", "Mardu Pyromancer", "tier2", "midrange", "midrange",
        "Spell-token engines with Young Pyromancer and Monastery Mentor",
        [
            (4, "Young Pyromancer"), (3, "Monastery Mentor"), (3, "Third Path Iconoclast"),
            (4, "Thoughtseize"), (4, "Fatal Push"), (4, "Lightning Bolt"),
            (4, "Lightning Helix"), (3, "Kolaghan's Command"), (3, "Dreadbore"),
            (4, "Fable of the Mirror-Breaker"), (2, "Path to Exile"),
            (4, "Blood Crypt"), (4, "Sacred Foundry"), (4, "Godless Shrine"),
            (4, "Blackcleave Cliffs"), (4, "Inspiring Vantage"), (1, "Swamp"), (1, "Mountain"),
        ],
        [(3, "Wear // Tear"), (3, "Rest in Peace"), (3, "Duress"), (3, "Anger of the Gods"), (3, "Unlicensed Hearse")],
        {"roles": {"Young Pyromancer": ["engine"], "Monastery Mentor": ["engine", "finisher"], "Fable of the Mirror-Breaker": ["engine"]}},
    ),
    (
        "modern", "tier2-abzan-midrange", "Abzan Midrange", "tier2", "midrange", "midrange",
        "Tarmogoyf, Solitude, and Liliana grind",
        [
            (4, "Thoughtseize"), (4, "Fatal Push"), (4, "Path to Exile"),
            (3, "Abrupt Decay"), (3, "Vanishing Verse"), (4, "Tarmogoyf"),
            (4, "Dark Confidant"), (3, "Scavenging Ooze"), (3, "Liliana of the Veil"),
            (3, "Solitude"), (3, "Skyclave Apparition"), (4, "Overgrown Tomb"),
            (4, "Godless Shrine"), (4, "Temple Garden"), (4, "Blooming Marsh"),
            (4, "Concealed Courtyard"), (1, "Swamp"), (1, "Plains"),
        ],
        [(3, "Rest in Peace"), (3, "Duress"), (3, "Knight of Autumn"), (3, "Leyline of the Void"), (3, "Portable Hole")],
        {"roles": {"Dark Confidant": ["engine"], "Liliana of the Veil": ["engine"], "Tarmogoyf": ["payoff"]}},
    ),
    (
        "modern", "tier2-mono-white-taxes", "Mono-White Taxes", "tier2", "tribal", "tribal",
        "Thalia taxes, Solitude-Ephemerate, and white pressure",
        [
            (4, "Thalia, Guardian of Thraben"), (3, "Thalia, Heretic Cathar"), (4, "Skyclave Apparition"),
            (4, "Adeline, Resplendent Cathar"), (3, "Brimaz, King of Oreskos"), (4, "Solitude"),
            (4, "Ephemerate"), (4, "Path to Exile"), (4, "Portable Hole"),
            (4, "Aether Vial"), (2, "Mutavault"), (20, "Plains"),
        ],
        [(4, "Rest in Peace"), (4, "Damping Sphere"), (4, "Get Lost"), (3, "Authority of the Consuls")],
        {"roles": {"Thalia, Guardian of Thraben": ["hate_piece", "early_play"], "Aether Vial": ["engine", "early_play"], "Solitude": ["cheap_removal", "eot_instant"]}},
    ),
    (
        "modern", "tier2-bant-spirits", "Bant Spirits", "tier2", "tempo", "tempo",
        "Mana elves accelerating Spell Queller and Collected Company Spirits",
        [
            (4, "Llanowar Elves"), (4, "Mausoleum Wanderer"), (4, "Rattlechains"),
            (4, "Supreme Phantom"), (4, "Spell Queller"), (3, "Selfless Spirit"),
            (3, "Shacklegeist"), (4, "Collected Company"), (4, "Path to Exile"),
            (2, "Force of Negation"), (4, "Hallowed Fountain"), (4, "Breeding Pool"),
            (4, "Temple Garden"), (4, "Seachrome Coast"), (4, "Botanical Sanctum"),
            (2, "Island"), (2, "Plains"),
        ],
        [(2, "Force of Negation"), (3, "Rest in Peace"), (3, "Dovin's Veto"), (4, "Knight of Autumn"), (3, "Portable Hole")],
        {"roles": {"Llanowar Elves": ["mana_dork", "early_play"], "Spell Queller": ["counter", "eot_instant"], "Collected Company": ["eot_instant", "payoff"]}, "cardRules": [{"card": "Collected Company", "holdForStep": "opp_end_step"}]},
    ),
    (
        "modern", "tier2-golgari-elves", "Golgari Elves", "tier2", "tribal", "tribal",
        "Heritage Druid mana bursts into Ezuri and Shaman of the Pack",
        [
            (4, "Llanowar Elves"), (4, "Elvish Mystic"), (4, "Heritage Druid"),
            (4, "Nettle Sentinel"), (4, "Elvish Clancaller"), (4, "Elvish Warmaster"),
            (4, "Ezuri, Renegade Leader"), (4, "Shaman of the Pack"), (4, "Collected Company"),
            (4, "Chord of Calling"), (4, "Overgrown Tomb"), (4, "Blooming Marsh"),
            (4, "Wastewood Verge"), (6, "Forest"), (2, "Swamp"),
        ],
        [(4, "Thoughtseize"), (4, "Fatal Push"), (4, "Scavenging Ooze"), (3, "Pick Your Poison")],
        {"roles": {"Heritage Druid": ["mana_dork", "engine"], "Ezuri, Renegade Leader": ["lord", "finisher"], "Shaman of the Pack": ["finisher"], "Collected Company": ["eot_instant", "payoff"]}},
    ),
    (
        "modern", "tier2-mono-blue-merfolk", "Mono-Blue Merfolk", "tier2", "tribal", "tribal",
        "Aether Vial Merfolk lords and Force of Negation",
        [
            (4, "Aether Vial"), (4, "Lord of Atlantis"), (4, "Master of the Pearl Trident"),
            (4, "Silvergill Adept"), (4, "Vodalian Hexcatcher"), (4, "Svyelun of Sea and Sky"),
            (4, "Merfolk Trickster"), (4, "Harbinger of the Tides"), (4, "Tishana's Tidebinder"),
            (4, "Force of Negation"), (4, "Mutavault"), (16, "Island"),
        ],
        [(4, "Mystical Dispute"), (4, "Unlicensed Hearse"), (4, "Damping Sphere"), (3, "Dismember")],
        {"roles": {"Aether Vial": ["engine", "early_play"], "Lord of Atlantis": ["lord"], "Master of the Pearl Trident": ["lord"], "Force of Negation": ["counter"]}},
    ),
    (
        "modern", "tier2-gruul-midrange", "Gruul Ragavan Midrange", "tier2", "midrange", "midrange",
        "Ragavan and elves ramping into Fable, Chariot, and Questing Beast",
        [
            (4, "Llanowar Elves"), (4, "Elvish Mystic"), (4, "Ragavan, Nimble Pilferer"),
            (4, "Tarmogoyf"), (4, "Bonecrusher Giant"), (4, "Fable of the Mirror-Breaker"),
            (4, "Esika's Chariot"), (3, "Questing Beast"), (4, "Lightning Bolt"),
            (3, "Abrade"), (4, "Stomping Ground"), (4, "Copperline Gorge"),
            (4, "Thornspire Verge"), (6, "Forest"), (4, "Mountain"),
        ],
        [(4, "Pick Your Poison"), (4, "Scavenging Ooze"), (4, "Unlicensed Hearse"), (3, "Anger of the Gods")],
        {"roles": {"Ragavan, Nimble Pilferer": ["early_play", "engine"], "Fable of the Mirror-Breaker": ["engine"], "Esika's Chariot": ["payoff"]}},
    ),
    (
        "modern", "rogue-mono-red-goblins", "Mono-Red Goblins", "rogue", "tribal", "tribal",
        "Aether Vial Goblins with Conspicuous Snoop and Krenko",
        [
            (4, "Aether Vial"), (4, "Skirk Prospector"), (4, "Conspicuous Snoop"),
            (4, "Goblin Warchief"), (4, "Goblin Piledriver"), (4, "Goblin Rabblemaster"),
            (4, "Rundvelt Hordemaster"), (3, "Krenko, Mob Boss"), (3, "Legion Warboss"),
            (4, "Lightning Bolt"), (2, "Mutavault"), (20, "Mountain"),
        ],
        [(4, "Abrade"), (4, "Unlicensed Hearse"), (4, "Damping Sphere"), (3, "Searing Blaze")],
        {"roles": {"Aether Vial": ["engine"], "Goblin Warchief": ["lord"], "Krenko, Mob Boss": ["finisher"]}},
    ),
    (
        "modern", "rogue-dimir-mill", "Dimir Mill", "rogue", "combo", "combo",
        "Ruin Crab and Tasha's Hideous Laughter backed by Force of Negation",
        [
            (4, "Ruin Crab"), (4, "Maddening Cacophony"), (4, "Tasha's Hideous Laughter"),
            (4, "Jace, the Perfected Mind"), (4, "Drown in the Loch"), (4, "Fatal Push"),
            (4, "Force of Negation"), (4, "Into the Story"), (4, "Consider"),
            (4, "Fabled Passage"), (4, "Watery Grave"), (4, "Darkslick Shores"),
            (4, "Gloomlake Verge"), (5, "Island"), (3, "Swamp"),
        ],
        [(4, "Thoughtseize"), (4, "Leyline of the Void"), (4, "Mystical Dispute"), (3, "Unlicensed Hearse")],
        {"roles": {"Ruin Crab": ["engine"], "Force of Negation": ["counter"], "Drown in the Loch": ["counter", "cheap_removal"]}},
    ),
    (
        "modern", "rogue-mono-black-midrange", "Mono-Black Midrange", "rogue", "midrange", "midrange",
        "Liliana, Dark Confidant, Sheoldred, and Gray Merchant drain",
        [
            (4, "Thoughtseize"), (4, "Fatal Push"), (4, "Gifted Aetherborn"),
            (4, "Dark Confidant"), (4, "Liliana of the Veil"), (4, "Nighthawk Scavenger"),
            (3, "Phyrexian Arena"), (4, "Sheoldred, the Apocalypse"), (3, "Gray Merchant of Asphodel"),
            (2, "Go for the Throat"), (4, "Castle Locthwain"), (20, "Swamp"),
        ],
        [(4, "Duress"), (4, "Leyline of the Void"), (4, "Unlicensed Hearse"), (3, "Feed the Swarm")],
        {"roles": {"Dark Confidant": ["engine"], "Liliana of the Veil": ["engine"], "Sheoldred, the Apocalypse": ["finisher"]}},
    ),
]


# Modern League budget decks (60+15, verified, format-legal, low-rarity focused)
MODERN_BUDGET_DECKS = [
    (
        "modern", "budget-burn", "Budget Mono-Red Burn", "budget", "burn", "burn",
        "Low-cost red haste creatures and direct damage spells",
        [
            (4, "Monastery Swiftspear"), (4, "Soul-Scar Mage"), (4, "Goblin Guide"),
            (4, "Ghitu Lavarunner"), (4, "Lightning Bolt"), (4, "Lava Spike"),
            (4, "Rift Bolt"), (4, "Skewer the Critics"), (4, "Searing Blaze"),
            (4, "Burst Lightning"), (2, "Light Up the Stage"), (18, "Mountain"),
        ],
        [(4, "Smash to Smithereens"), (4, "Tormod's Crypt"), (4, "Roiling Vortex"), (3, "Skullcrack")],
        {"keyCards": ["Lightning Bolt", "Monastery Swiftspear", "Lava Spike", "Rift Bolt"]},
    ),
    (
        "modern", "budget-merfolk", "Budget Mono-Blue Merfolk", "budget", "tribal", "tempo",
        "Classic Merfolk lords and tempo bounce on a budget",
        [
            (4, "Kumena's Speaker"), (4, "Cursecatcher"), (4, "Silvergill Adept"),
            (4, "Lord of Atlantis"), (4, "Master of the Pearl Trident"), (4, "Merfolk Trickster"),
            (4, "Harbinger of the Tides"), (4, "Merrow Reejerey"), (4, "Consider"),
            (4, "Vapor Snag"), (2, "Spell Pierce"), (18, "Island"),
        ],
        [(4, "Negate"), (4, "Relic of Progenitus"), (4, "Hurkyl's Recall"), (3, "Dismember")],
        {"keyCards": ["Lord of Atlantis", "Master of the Pearl Trident", "Silvergill Adept", "Merfolk Trickster"]},
    ),
    (
        "modern", "budget-elves", "Budget Mono-Green Elves", "budget", "tribal", "aggro",
        "Mana-dork Elf swarm snowballing into lords and overrun",
        [
            (4, "Llanowar Elves"), (4, "Elvish Mystic"), (4, "Nettle Sentinel"),
            (4, "Heritage Druid"), (4, "Dwynen's Elite"), (4, "Elvish Visionary"),
            (4, "Elvish Archdruid"), (4, "Elvish Clancaller"), (4, "Ezuri, Renegade Leader"),
            (4, "Lead the Stampede"), (2, "Collected Company"), (18, "Forest"),
        ],
        [(4, "Reclamation Sage"), (4, "Scavenging Ooze"), (4, "Damping Sphere"), (3, "Heroic Intervention")],
        {"keyCards": ["Elvish Archdruid", "Ezuri, Renegade Leader", "Heritage Druid", "Llanowar Elves"]},
    ),
    (
        "modern", "budget-mono-black", "Budget Mono-Black Devotion", "budget", "midrange", "midrange",
        "Discard, removal, and Gray Merchant of Asphodel drain",
        [
            (4, "Duress"), (4, "Fatal Push"), (4, "Gifted Aetherborn"),
            (4, "Sign in Blood"), (4, "Gatekeeper of Malakir"), (4, "Geralf's Messenger"),
            (4, "Phyrexian Obliterator"), (4, "Gray Merchant of Asphodel"), (4, "Go for the Throat"),
            (2, "Languish"), (22, "Swamp"),
        ],
        [(4, "Nihil Spellbomb"), (4, "Feed the Swarm"), (4, "Damping Sphere"), (3, "Inquisition of Kozilek")],
        {"keyCards": ["Gray Merchant of Asphodel", "Gifted Aetherborn", "Fatal Push", "Geralf's Messenger"]},
    ),
    (
        "modern", "budget-azorius-tempo", "Budget Azorius Flyers", "budget", "tempo", "tempo",
        "Cheap evasive spirits and countermagic",
        [
            (4, "Mausoleum Wanderer"), (4, "Spectral Sailor"), (4, "Rattlechains"),
            (4, "Supreme Phantom"), (4, "Empyrean Eagle"), (4, "Spell Queller"),
            (4, "Remand"), (4, "Path to Exile"), (4, "Opt"),
            (2, "Mana Leak"), (4, "Glacial Fortress"), (4, "Seachrome Coast"),
            (7, "Island"), (7, "Plains"),
        ],
        [(4, "Rest in Peace"), (4, "Disenchant"), (4, "Negate"), (3, "Stony Silence")],
        {"keyCards": ["Spell Queller", "Supreme Phantom", "Remand", "Path to Exile"]},
    ),
    (
        "modern", "budget-gruul-stompy", "Budget Gruul Stompy", "budget", "aggro", "aggro",
        "Fast green creatures backed by red burn and haste",
        [
            (4, "Experiment One"), (4, "Pelt Collector"), (4, "Burning-Tree Emissary"),
            (4, "Strangleroot Geist"), (4, "Steel Leaf Champion"), (4, "Bloodbraid Elf"),
            (4, "Bonecrusher Giant"), (4, "Lightning Bolt"), (4, "Atarka's Command"),
            (2, "Rancor"), (4, "Rootbound Crag"), (4, "Copperline Gorge"),
            (9, "Forest"), (5, "Mountain"),
        ],
        [(4, "Abrade"), (4, "Scavenging Ooze"), (4, "Destructive Revelry"), (3, "Damping Sphere")],
        {"keyCards": ["Bloodbraid Elf", "Burning-Tree Emissary", "Atarka's Command", "Lightning Bolt"]},
    ),
]

# Clean verified, format-legal replacements for unverified cards in migrated school decks
UNVERIFIED_REPLACEMENTS = {
    "Palace Jailer": ["Skyclave Apparition", "Banishing Light", "Generous Gift"],
    "Moraug, Fury of Akoum": ["Hellkite Charger", "Aurelia, the Warleader", "Etali, Primal Storm"],
    "Sylvan Library": ["Harmonize", "Abundant Harvest", "Beast Whisperer", "Rishkar's Expertise"],
    "Victimize": ["Dread Return", "Reanimate", "Unburial Rites"],
    "Ripples of Potential": ["Heroic Intervention", "Arcane Denial", "Counterspell"],
    "Regal Behemoth": ["Ghalta, Stampede Tyrant", "Etali, Primal Storm", "Beast Whisperer"],
    "Welcome to . . .": ["Rhythm of the Wild", "Heroic Intervention", "Fervor"],
    "Professor Hojo": ["Swords to Plowshares", "Path to Exile", "Generous Gift"],
    "Ultimate Magic: Holy": ["Teferi's Protection", "Flawless Maneuver", "Austere Command"],
    "Zurgo Stormrender": ["Boros Charm", "Anguished Unmaking", "Vindicate"],
    "Firebender Ascension": ["Fervor", "Chandra, Torch of Defiance", "Boros Charm"],
    "Grenzo, Havoc Raiser": ["Goblin Chieftain", "Pashalik Mons", "Fervor"],
    "New Blood": ["Vampire Nocturnus", "Anguished Unmaking", "Go for the Throat"],
    "Master of Cruelties": ["Aurelia, the Warleader", "Gisela, Blade of Goldnight", "Vindicate"],
    "Emet-Selch of the Third Seat": ["Baleful Strix", "Fact or Fiction", "Night's Whisper"],
    "Lethal Scheme": ["Go for the Throat", "Deadly Rollick", "Anguished Unmaking"],
    "The Ur-Dragon": ["Tiamat", "Scion of the Ur-Dragon", "Ramos, Dragon Engine"],
    "Yuriko, the Tiger's Shadow": ["Satoru, the Infiltrator", "Baleful Strix"],
    "Pyromancer's Goggles": ["Chandra, Flameshaper", "Stock Up", "Burst Lightning"],
    "Carpet of Flowers": ["Veil of Summer", "Abundant Harvest", "Nature's Claim"],
    "Snow-Covered Plains": ["Plains"],
    "Snow-Covered Swamp": ["Swamp"],
    "Snow-Covered Wastes": ["Wastes"],
    "Nethergoyf": ["Psychic Frog", "Barrowgoyf", "Murktide Regent", "Ledger Shredder"],
}

# Verified, format-legal sideboard staples by format and color (used to give every 60-card deck a legal 15-card SB)
SIDEBOARD_POOLS = {
    "standard": {
        "W": ["Rest in Peace", "Get Lost", "Authority of the Consuls", "Elspeth's Smite", "Day of Judgment", "Disenchant", "Sheltered by Ghosts"],
        "U": ["Negate", "Disdainful Stroke", "Essence Scatter", "Spell Pierce", "Into the Flood Maw", "Unsummon", "Stock Up"],
        "B": ["Duress", "Pilfer", "Strategic Betrayal", "Stab", "Bitter Triumph", "Withering Torment", "Deadly Cover-Up", "Shoot the Sheriff"],
        "R": ["Abrade", "Torch the Tower", "Scorching Dragonfire", "Sunspine Lynx", "Burst Lightning", "Pyroclasm"],
        "G": ["Pick Your Poison", "Keen-Eyed Curator", "Pawpatch Formation", "Snakeskin Veil", "Scavenging Ooze"],
        "C": ["Soul-Guide Lantern", "Ghost Vacuum", "Demolition Field"],
    },
    "pioneer": {
        "W": ["Rest in Peace", "Portable Hole", "Get Lost", "Authority of the Consuls", "Disenchant", "Deafening Silence"],
        "U": ["Mystical Dispute", "Negate", "Disdainful Stroke", "Aether Gust", "Spell Pierce", "Narset, Parter of Veils"],
        "B": ["Thoughtseize", "Duress", "Go Blank", "Fatal Push", "Feed the Swarm", "Extinction Event", "Bitter Triumph"],
        "R": ["Abrade", "Rending Volley", "Anger of the Gods", "Roiling Vortex", "Fry", "Brotherhood's End"],
        "G": ["Pick Your Poison", "Scavenging Ooze", "Keen-Eyed Curator", "Back to Nature", "Knight of Autumn"],
        "C": ["Unlicensed Hearse", "Damping Sphere", "Pithing Needle", "Soul-Guide Lantern", "Grafdigger's Cage"],
    },
    "modern": {
        "W": ["Rest in Peace", "Stony Silence", "Path to Exile", "Wear // Tear", "Disenchant", "Wrath of God", "Dovin's Veto"],
        "U": ["Mystical Dispute", "Force of Negation", "Negate", "Spell Pierce", "Hurkyl's Recall", "Flusterstorm"],
        "B": ["Thoughtseize", "Duress", "Leyline of the Void", "Fatal Push", "Dismember", "Feed the Swarm", "Nihil Spellbomb"],
        "R": ["Abrade", "Smash to Smithereens", "Blood Moon", "Pyroclasm", "Roiling Vortex", "Alpine Moon", "Wear // Tear"],
        "G": ["Veil of Summer", "Force of Vigor", "Pick Your Poison", "Scavenging Ooze", "Reclamation Sage", "Nature's Claim"],
        "C": ["Damping Sphere", "Unlicensed Hearse", "Relic of Progenitus", "Tormod's Crypt", "Grafdigger's Cage", "Pithing Needle"],
    },
    "pauper": {
        "W": ["Dust to Dust", "Standard Bearer", "Prismatic Strands", "Destroy Evil", "Dawnbringer Cleric", "Revoke Existence"],
        "U": ["Blue Elemental Blast", "Hydroblast", "Dispel", "Annul", "Negate", "Spell Pierce", "Turn Aside"],
        "B": ["Duress", "Nihil Spellbomb", "Cast Down", "Suffocating Fumes", "Arms of Hadar", "Chainer's Edict", "Diabolic Edict"],
        "R": ["Pyroblast", "Red Elemental Blast", "Gorilla Shaman", "Cast into the Fire", "Electrickery", "Fiery Cannonade", "Smash to Smithereens"],
        "G": ["Weather the Storm", "Deglamer", "Gleeful Sabotage", "Scattershot Archer", "Moment's Peace", "Naturalize"],
        "C": ["Relic of Progenitus", "Tormod's Crypt", "Faerie Macabre"],
    },
    "legacy": {
        "W": ["Swords to Plowshares", "Rest in Peace", "Deafening Silence", "Containment Priest", "Disenchant", "Surgical Extraction"],
        "U": ["Flusterstorm", "Hydroblast", "Blue Elemental Blast", "Submerge", "Force of Negation", "Spell Pierce", "Mystical Dispute"],
        "B": ["Thoughtseize", "Duress", "Surgical Extraction", "Faerie Macabre", "Leyline of the Void", "Fatal Push", "Plague Engineer"],
        "R": ["Pyroblast", "Red Elemental Blast", "Meltdown", "Abrade", "Blood Moon", "Pyroclasm"],
        "G": ["Veil of Summer", "Force of Vigor", "Endurance", "Nature's Claim", "Scavenging Ooze", "Pick Your Poison"],
        "C": ["Grafdigger's Cage", "Tormod's Crypt", "Pithing Needle", "Damping Sphere", "Relic of Progenitus"],
    },
}

# Unused verified meta-decks to ingest from Mage.Web.Client/public/meta-decks/
# (source_filename, target_format, target_slug, kind, archetype)
INGEST_META_DECKS = [
    # Standard (+7)
    ("standard-golgari-squirrels.dck", "standard", "tier2-golgari-squirrels", "tier2", "tribal"),
    ("standard-gruul-dragons.dck", "standard", "tier2-gruul-dragons", "tier2", "midrange"),
    ("standard-hare-apparent-tokens.dck", "standard", "rogue-hare-apparent-tokens", "rogue", "tribal"),
    ("standard-izzet-prowess.dck", "standard", "tier1-izzet-prowess-meta", "tier1", "tempo"),
    ("standard-mono-black-reanimator.dck", "standard", "tier2-mono-black-reanimator", "tier2", "graveyard"),
    ("standard-mono-blue-terror.dck", "standard", "tier2-mono-blue-terror", "tier2", "tempo"),
    ("standard-mono-white-lifegain.dck", "standard", "rogue-mono-white-lifegain", "rogue", "tribal"),
    # Modern (+7)
    ("modern-affinity.dck", "modern", "tier1-affinity-meta", "tier1", "aggro"),
    ("modern-eldrazi-ramp.dck", "modern", "tier1-eldrazi-ramp", "tier1", "ramp"),
    ("modern-eldrazi.dck", "modern", "tier2-eldrazi-aggro", "tier2", "midrange"),
    ("modern-mono-black-rats.dck", "modern", "rogue-mono-black-rats", "rogue", "tribal"),
    ("modern-mono-green-elves.dck", "modern", "tier2-mono-green-elves", "tier2", "tribal"),
    ("modern-mono-white-soul-sisters.dck", "modern", "rogue-soul-sisters", "rogue", "tribal"),
    ("modern-selesnya-bogles.dck", "modern", "tier2-selesnya-bogles", "tier2", "aggro"),
    # Pioneer (+6)
    ("pioneer-gruul-dinosaurs.dck", "pioneer", "tier2-gruul-dinosaurs", "tier2", "ramp"),
    ("pioneer-jeskai-ensoul.dck", "pioneer", "tier2-jeskai-ensoul", "tier2", "aggro"),
    ("pioneer-jund-sacrifice.dck", "pioneer", "tier1-jund-sacrifice", "tier1", "sacrifice"),
    ("pioneer-mono-black-zombies.dck", "pioneer", "rogue-mono-black-zombies", "rogue", "tribal"),
    ("pioneer-mono-white-humans.dck", "pioneer", "tier1-mono-white-humans", "tier1", "tribal"),
    ("pioneer-nykthos-ramp.dck", "pioneer", "tier2-nykthos-ramp", "tier2", "ramp"),
    # Pauper (+9)
    ("pauper-blue-terror.dck", "pauper", "tier1-blue-terror", "tier1", "tempo"),
    ("pauper-grixis-affinity.dck", "pauper", "tier1-grixis-affinity", "tier1", "midrange"),
    ("pauper-mono-black-devotion.dck", "pauper", "tier2-mono-black-devotion", "tier2", "midrange"),
    ("pauper-mono-green-stompy.dck", "pauper", "tier2-mono-green-stompy", "tier2", "aggro"),
    ("pauper-mono-white-heroic.dck", "pauper", "tier2-mono-white-heroic", "tier2", "aggro"),
    ("pauper-selesnya-bogles.dck", "pauper", "tier1-selesnya-bogles", "tier1", "aggro"),
    ("pauper-slivers.dck", "pauper", "rogue-slivers", "rogue", "tribal"),
    ("pauper-tron.dck", "pauper", "tier1-tron-control", "tier1", "control"),
    ("pauper-walls-combo.dck", "pauper", "tier1-walls-combo", "tier1", "combo"),
    # Commander (+11 verified commanders from commander + duel_commander)
    ("commander-ayula-queen-among-bears.dck", "commander", "tier2-ayula-bears", "tier2", "tribal"),
    ("commander-ghalta-primal-hunger.dck", "commander", "tier2-ghalta-stompy", "tier2", "ramp"),
    ("commander-ghoulcaller-gisa.dck", "commander", "tier2-ghoulcaller-gisa", "tier2", "sacrifice"),
    ("commander-sram-senior-edificer.dck", "commander", "tier1-sram-auras", "tier1", "aggro"),
    ("commander-talrand-sky-summoner.dck", "commander", "tier1-talrand-control", "tier1", "control"),
    ("commander-tatyova-benthic-druid.dck", "commander", "tier1-tatyova-landfall", "tier1", "ramp"),
    ("duel_commander-balmor-battlemage-captain.dck", "commander", "tier1-balmor-tempo", "tier1", "tempo"),
    ("duel_commander-hapatra-vizier-of-poisons.dck", "commander", "tier2-hapatra-counters", "tier2", "midrange"),
    ("duel_commander-judith-the-scourge-diva.dck", "commander", "tier2-judith-sacrifice", "tier2", "sacrifice"),
    ("duel_commander-rafiq-of-the-many.dck", "commander", "tier1-rafiq-exalted", "tier1", "aggro"),
    ("duel_commander-torbran-thane-of-red-fell.dck", "commander", "tier2-torbran-burn", "tier2", "burn"),
]

BASICS = {"W": "Plains", "U": "Island", "B": "Swamp", "R": "Mountain", "G": "Forest"}
BASIC_TO_COLOR = {"Plains": "W", "Island": "U", "Swamp": "B", "Mountain": "R", "Forest": "G"}
COLOR_MAP = {"white": "W", "blue": "U", "black": "B", "red": "R", "green": "G"}


def load_legality_index():
    """Builds exact format legality and printing tables matching playmat-catalog-build."""
    sets = {}
    for p in glob.glob(os.path.join(BOOSTERS_DIR, "*.toml")):
        d = tomllib.load(open(p, "rb"))
        for s in d.get("sets", []):
            sets[s["code"]] = s
    as_of = "2026-12-31"
    rot_sets = sorted(
        [s for s in sets.values() if s.get("rotation_set") and s.get("release_date", "") <= as_of],
        key=lambda s: s["release_date"],
        reverse=True,
    )
    std_earliest = rot_sets[2]["release_date"] if len(rot_sets) >= 3 else "2023-09-08"
    base_bans = set(tomllib.load(open(os.path.join(FORMATS_DIR, "base.toml"), "rb")).get("banned", []))

    def load_fmt(toml_name):
        f = tomllib.load(open(os.path.join(FORMATS_DIR, toml_name), "rb"))
        banned = set(f.get("banned", []))
        if f.get("include_constructed_base_bans"):
            banned |= base_bans
        rule = f.get("set_rule", "")
        since = f.get("set_since", "")
        if rule == "standard_rotation":
            ls = {c for c, s in sets.items() if s.get("set_type") in ("EXPANSION", "CORE", "SUPPLEMENTAL_STANDARD_LEGAL") and s.get("release_date", "") >= std_earliest}
        elif rule == "standard_since":
            ls = {c for c, s in sets.items() if s.get("set_type") in ("EXPANSION", "CORE", "SUPPLEMENTAL_STANDARD_LEGAL") and s.get("release_date", "") >= since}
        elif rule == "modern_since":
            ls = {c for c, s in sets.items() if s.get("set_type") in ("EXPANSION", "CORE", "SUPPLEMENTAL_STANDARD_LEGAL", "SUPPLEMENTAL_MODERN_LEGAL") and s.get("release_date", "") >= since}
        elif rule == "eternal":
            ls = {c for c, s in sets.items() if s.get("set_type") not in ("JOKE_SET", "CUSTOM_SET", "MAGIC_ARENA", "REMIX")}
        else:
            ls = set(sets.keys())
        ls |= set(f.get("extra_sets", []))
        return ls, banned

    fmt_rules = {
        "standard": load_fmt("constructed-standard.toml"),
        "pioneer": load_fmt("constructed-pioneer.toml"),
        "modern": load_fmt("constructed-modern.toml"),
        "pauper": load_fmt("constructed-pauper.toml"),
        "commander": load_fmt("variant-magic-commander.toml"),
        "brawl": load_fmt("variant-magic-brawl.toml"),
        "legacy": load_fmt("constructed-legacy.toml"),
    }

    card_sets = defaultdict(set)
    card_rarities = defaultdict(set)
    card_printings = defaultdict(list)
    code_re = re.compile(r'super\("[^"]+",\s*"([A-Z0-9]+)"')
    card_re = re.compile(r'cards\.add\(new SetCardInfo\("([^"]+)",\s*"?([^",]+)"?,\s*Rarity\.([A-Z]+)')
    for jp in sorted(glob.glob(os.path.join(MAGE_SETS_DIR, "*.java"))):
        txt = open(jp, errors="ignore").read()
        cm = code_re.search(txt)
        if not cm:
            continue
        sc = cm.group(1)
        for m in card_re.finditer(txt):
            cname, cnum, rar = m.group(1), m.group(2).strip(), m.group(3)
            card_sets[cname].add(sc)
            card_rarities[cname].add((sc, rar))
            card_printings[cname].append((sc, cnum, rar))

    return fmt_rules, card_sets, card_rarities, card_printings


def is_card_legal(card, fmt, fmt_rules, card_sets, card_rarities):
    if card in ("Plains", "Island", "Swamp", "Mountain", "Forest", "Wastes"):
        return True
    legal_sets, banned = fmt_rules[fmt]
    if card in banned:
        return False
    if not (card_sets.get(card, set()) & legal_sets):
        return False
    if fmt == "pauper":
        if not any(sc in legal_sets and r in ("COMMON", "LAND") for sc, r in card_rarities.get(card, ())):
            return False
    return True


def printing_for(card, views, fmt=None, fmt_rules=None, card_printings=None):
    if card in BASIC_PRINTINGS:
        return BASIC_PRINTINGS[card]
    if fmt and fmt_rules and card_printings:
        legal_sets, _ = fmt_rules[fmt]
        for sc, num, rar in card_printings.get(card, ()):
            if sc in legal_sets and (fmt != "pauper" or rar in ("COMMON", "LAND")):
                return (sc, num)
    v = views.get(card)
    if v and v.get("expansionSetCode") and v.get("cardNumber"):
        return (v["expansionSetCode"], str(v["cardNumber"]))
    if card_printings and card in card_printings:
        sc, num, _ = card_printings[card][0]
        return (sc, num)
    return ("FDN", "1")


def parse_dck(path):
    name = os.path.splitext(os.path.basename(path))[0]
    main, sb = [], []
    with open(path, encoding="utf-8") as f:
        for raw in f:
            s = raw.strip()
            if not s or s.startswith("//") or s.startswith("#") or s.startswith("LAYOUT "):
                continue
            if s.startswith("NAME:"):
                name = s[5:].strip()
                continue
            is_sb = s.startswith("SB:")
            if is_sb:
                s = s[3:].strip()
            m = re.match(r"(\d+)\s+(?:\[([^\]]+)\]\s+)?(.+)$", s)
            if m:
                cnt = int(m.group(1))
                code_num = m.group(2) or ""
                card = m.group(3).strip()
                (sb if is_sb else main).append((cnt, code_num, card))
    return name, main, sb


def write_dck(path, name, main, sb, views, fmt=None, fmt_rules=None, card_printings=None):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    lines = [f"NAME:{name}"]
    for item in main:
        if len(item) == 2:
            cnt, card = item
            sc, num = printing_for(card, views, fmt, fmt_rules, card_printings)
            lines.append(f"{cnt} [{sc}:{num}] {card}")
        else:
            cnt, cn, card = item
            if cn:
                lines.append(f"{cnt} [{cn}] {card}")
            else:
                sc, num = printing_for(card, views, fmt, fmt_rules, card_printings)
                lines.append(f"{cnt} [{sc}:{num}] {card}")
    for item in sb:
        if len(item) == 2:
            cnt, card = item
            sc, num = printing_for(card, views, fmt, fmt_rules, card_printings)
            lines.append(f"SB: {cnt} [{sc}:{num}] {card}")
        else:
            cnt, cn, card = item
            if cn:
                lines.append(f"SB: {cnt} [{cn}] {card}")
            else:
                sc, num = printing_for(card, views, fmt, fmt_rules, card_printings)
                lines.append(f"SB: {cnt} [{sc}:{num}] {card}")
    with open(path, "w", encoding="utf-8") as f:
        f.write("\n".join(lines) + "\n")


def colors_of_cards(entries, views):
    found = set()
    for item in entries:
        card = item[-1]
        if card in BASIC_TO_COLOR:
            found.add(BASIC_TO_COLOR[card])
        v = views.get(card)
        if v:
            col = v.get("color", {})
            for k, letter in COLOR_MAP.items():
                if col.get(k):
                    found.add(letter)
    return "".join(c for c in "WUBRG" if c in found)


def build_legal_sideboard(fmt, colors, main_entries, verified, views, fmt_rules, card_sets, card_rarities, card_printings):
    """Builds a curated, format-legal, verified 15-card sideboard respecting 4-copy limits across main+SB."""
    main_counts = Counter()
    for item in main_entries:
        main_counts[item[-1]] += item[0]
    pool = SIDEBOARD_POOLS.get(fmt, SIDEBOARD_POOLS["modern"])
    cands = []
    for c in (colors or ""):
        cands.extend(pool.get(c, []))
    cands.extend(pool.get("C", []))
    # Fallback colorless/matching pool if very narrow
    if len(cands) < 6:
        for c in ("W", "U", "B", "R", "G"):
            if c in colors:
                cands.extend(pool.get(c, []))
    seen = set()
    legal_cands = []
    for card in cands:
        if card in seen:
            continue
        seen.add(card)
        if card in verified and is_card_legal(card, fmt, fmt_rules, card_sets, card_rarities):
            # Ensure card's colors are subset of deck colors (or colorless)
            card_cols = colors_of_cards([(1, card)], views)
            if not card_cols or all(ch in colors for ch in card_cols):
                legal_cands.append(card)
    sb = []
    total = 0
    for card in legal_cands:
        if total >= 15:
            break
        room = 4 - main_counts.get(card, 0)
        if room <= 0:
            continue
        add = min(3, room, 15 - total)
        if add > 0:
            sc, num = printing_for(card, views, fmt, fmt_rules, card_printings)
            sb.append((add, f"{sc}:{num}", card))
            main_counts[card] += add
            total += add
    # Second pass up to 4 copies if still under 15
    if total < 15:
        for idx, (cnt, cn, card) in enumerate(sb):
            if total >= 15:
                break
            room = 4 - main_counts.get(card, 0)
            if room > 0:
                add = min(room, 15 - total)
                sb[idx] = (cnt + add, cn, card)
                main_counts[card] += add
                total += add
    assert total == 15, f"Could not assemble 15-card SB for {fmt} colors={colors} (got {total})"
    return sb


def clean_unverified_in_deck(fmt, main, sb, verified, views, fmt_rules, card_sets, card_rarities, card_printings):
    """Replaces any unverified card with a verified, format-legal, singleton-safe equivalent."""
    is_singleton = fmt in ("commander", "brawl")
    deck_colors = set(colors_of_cards(main + sb, views))
    # For Commander/Brawl, restrict to commander color identity
    if is_singleton and sb:
        cmd_v = views.get(sb[0][-1], {})
        ci = cmd_v.get("originalColorIdentity") or {}
        if isinstance(ci, dict):
            ci_set = {letter for k, letter in COLOR_MAP.items() if ci.get(k)}
            if ci_set:
                deck_colors = ci_set

    existing = Counter()
    for cnt, _, card in main + sb:
        existing[card] += cnt

    def pick_replacement(card, cnt, is_commander_slot):
        opts = UNVERIFIED_REPLACEMENTS.get(card, [])
        for cand in opts:
            if cand not in verified:
                continue
            if not is_card_legal(cand, fmt, fmt_rules, card_sets, card_rarities):
                continue
            if is_singleton and existing.get(cand, 0) > 0:
                continue
            if not is_singleton and existing.get(cand, 0) + cnt > 4:
                continue
            if not is_commander_slot:
                cc = set(colors_of_cards([(1, cand)], views))
                if deck_colors and cc and not cc.issubset(deck_colors):
                    continue
            sc, num = printing_for(cand, views, fmt, fmt_rules, card_printings)
            existing[cand] += cnt
            return (cnt, f"{sc}:{num}", cand)
        # Fallback basic land of matching color
        for col in "WUBRG":
            if col in deck_colors:
                basic = BASICS[col]
                sc, num = BASIC_PRINTINGS[basic]
                return (cnt, f"{sc}:{num}", basic)
        sc, num = BASIC_PRINTINGS["Forest"]
        return (cnt, f"{sc}:{num}", "Forest")

    new_main, new_sb = [], []
    for cnt, cn, card in main:
        if card in verified:
            new_main.append((cnt, cn, card))
        else:
            new_main.append(pick_replacement(card, cnt, False))
    for cnt, cn, card in sb:
        if card in verified:
            new_sb.append((cnt, cn, card))
        else:
            new_sb.append(pick_replacement(card, cnt, is_singleton))

    # Merge any duplicate lines created by basic-land fallback
    def merge_lines(entries):
        merged = {}
        order = []
        for cnt, cn, card in entries:
            if card not in merged:
                merged[card] = [cnt, cn]
                order.append(card)
            else:
                merged[card][0] += cnt
        return [(merged[c][0], merged[c][1], c) for c in order]

    return merge_lines(new_main), merge_lines(new_sb)


def generate_brews(verified, views, fmt_rules, card_sets, card_rarities, card_printings, existing_nonbasics):
    """Generates 30 procedural, format-legal, verified Karsten-manabase FNM brews per priority Constructed format."""
    print("Generating procedural FNM brew pools (30 per Constructed priority format)...")
    # Pre-classify all verified cards once from views.json
    cards_meta = {}
    dual_lands_all = []
    for name in verified:
        v = views.get(name)
        if not v:
            continue
        if v.get("isToken") or v.get("extraDeckCard") or v.get("isDoubleFacedCard") and "//" in name and not v.get("manaCostLeftStr"):
            pass
        types = set(v.get("cardTypes") or [])
        subtypes = set(v.get("subTypes") or [])
        supertypes = set(v.get("superTypes") or [])
        rules = " ".join(v.get("rules") or []).lower()
        cost_str = "".join(v.get("manaCostLeftStr") or [])
        mv = int(v.get("manaValue") or 0)
        col = v.get("color") or {}
        cols = {letter for k, letter in COLOR_MAP.items() if col.get(k)}
        # Check color pips in mana cost
        pips = Counter(re.findall(r"\{([WUBRG])\}", cost_str))
        for c in pips:
            cols.add(c)
        # Skip hybrid/phyrexian/weird costs or unplayable cards
        if "{X}" in cost_str and mv <= 1:
            continue
        if "BASIC" in supertypes:
            continue

        if "LAND" in types:
            # Detect dual/fixing lands that produce 2+ colors
            produces = set()
            for sym, c in (("{w}", "W"), ("{u}", "U"), ("{b}", "B"), ("{r}", "R"), ("{g}", "G")):
                if f"add {sym}" in rules or f"or {sym}" in rules or f"{sym} or" in rules:
                    produces.add(c)
            for st, c in (("Plains", "W"), ("Island", "U"), ("Swamp", "B"), ("Mountain", "R"), ("Forest", "G")):
                if st in subtypes:
                    produces.add(c)
            if len(produces) >= 2:
                etb_tapped = ("enters tapped" in rules or "enters the battlefield tapped" in rules) and "unless" not in rules and "pay 2 life" not in rules
                dual_lands_all.append({
                    "name": name,
                    "produces": produces,
                    "tapped": etb_tapped,
                })
            continue

        if not cols:
            continue
        is_creature = "CREATURE" in types
        is_instant = "INSTANT" in types
        is_sorcery = "SORCERY" in types
        is_pw = "PLANESWALKER" in types
        if mv == 0 or mv > 6:
            continue
        try:
            power = int(str(v.get("power") or "0"))
            tough = int(str(v.get("toughness") or "0"))
        except ValueError:
            power, tough = 0, 0
        if is_creature and (power <= 0 or tough <= 0):
            continue
        # Reject complex/unusable mechanics
        if any(bad in rules for bad in ("ante", "subgame", "sticker", "attraction", "meld", "mutate", "daybound")):
            continue

        is_removal = bool(re.search(
            r"destroy target (?:creature|nonland permanent)|exile target (?:creature|nonland permanent)|"
            r"deals \d+ damage to target creature|deals \d+ damage to any target|"
            r"target creature gets -\d+/-\d+|return target (?:creature|nonland permanent) .* to its owner's hand",
            rules,
        ))
        is_burn = bool(re.search(r"deals \d+ damage to any target|deals \d+ damage to target player|each opponent loses \d+ life", rules))
        is_counter = "counter target" in rules and is_instant
        is_sweeper = bool(re.search(r"destroy all creatures|exile all creatures|all creatures get -\d+/-\d+|deals \d+ damage to each creature", rules))
        is_draw = bool(re.search(r"draw (?:two|three|a) cards?|scry \d+, then draw|look at the top \d+ cards", rules))
        is_ramp = bool(re.search(r"add \{[wubrgc]\}|search your library for a basic land", rules))
        is_pump = bool(re.search(r"target creature gets \+\d+/\+\d+|creatures you control get \+\d+/\+\d+", rules))
        has_flying = "flying" in rules
        has_haste = "haste" in rules
        has_lifelink = "lifelink" in rules
        has_trample = "trample" in rules
        has_vigilance = "vigilance" in rules
        has_deathtouch = "deathtouch" in rules

        if not is_creature and not (is_removal or is_burn or is_counter or is_sweeper or is_draw or is_ramp or is_pump or is_pw):
            continue

        # Quality heuristic
        if is_creature:
            score = (1.15 * power + 0.85 * tough) / max(1.2, float(mv))
            score += 0.25 * (has_flying + has_haste + has_trample + has_lifelink + has_vigilance + has_deathtouch)
            if is_removal or is_draw or is_ramp:
                score += 0.35
        else:
            score = 0.8
            if is_removal:
                score += 1.1 + (0.3 if mv <= 2 else 0.0) + (0.2 if is_instant else 0.0)
            if is_burn:
                score += 1.0 + (0.3 if mv <= 2 else 0.0)
            if is_counter:
                score += 1.05 + (0.25 if mv <= 2 else 0.0)
            if is_sweeper:
                score += 1.25
            if is_draw:
                score += 0.9 + (0.2 if mv <= 3 else 0.0)
            if is_ramp:
                score += 1.0 + (0.25 if mv <= 2 else 0.0)
            if is_pw:
                score += 1.25
            if is_pump:
                score += 0.7

        cards_meta[name] = {
            "name": name,
            "mv": mv,
            "colors": cols,
            "pips": pips,
            "is_creature": is_creature,
            "is_removal": is_removal,
            "is_burn": is_burn,
            "is_counter": is_counter,
            "is_sweeper": is_sweeper,
            "is_draw": is_draw,
            "is_ramp": is_ramp,
            "is_pump": is_pump,
            "is_pw": is_pw,
            "score": score,
        }

    # 30 distinct color+archetype brew blueprints per format (high color & playstyle diversity)
    BLUEPRINTS = [
        ("W", "aggro", "White Weenie Brew"),
        ("U", "tempo", "Mono-Blue Skies Brew"),
        ("B", "midrange", "Mono-Black Midrange Brew"),
        ("R", "burn", "Mono-Red Sligh Brew"),
        ("G", "ramp", "Mono-Green Stompy Brew"),
        ("WU", "control", "Azorius Control Brew"),
        ("WU", "tempo", "Azorius Flyers Brew"),
        ("UB", "control", "Dimir Control Brew"),
        ("UB", "tempo", "Dimir Flash Brew"),
        ("BR", "aggro", "Rakdos Aggro Brew"),
        ("BR", "midrange", "Rakdos Midrange Brew"),
        ("RG", "aggro", "Gruul Aggro Brew"),
        ("RG", "ramp", "Gruul Monsters Brew"),
        ("GW", "aggro", "Selesnya Beatdown Brew"),
        ("GW", "midrange", "Selesnya Midrange Brew"),
        ("WB", "midrange", "Orzhov Midrange Brew"),
        ("WB", "control", "Orzhov Control Brew"),
        ("UR", "tempo", "Izzet Spells Brew"),
        ("UR", "burn", "Izzet Burn Brew"),
        ("BG", "midrange", "Golgari Rock Brew"),
        ("BG", "ramp", "Golgari Ramp Brew"),
        ("RW", "aggro", "Boros Aggro Brew"),
        ("RW", "burn", "Boros Burn Brew"),
        ("GU", "tempo", "Simic Flash Brew"),
        ("GU", "ramp", "Simic Ramp Brew"),
        ("WUB", "control", "Esper Control Brew"),
        ("BRG", "midrange", "Jund Midrange Brew"),
        ("RGW", "midrange", "Naya Zoo Brew"),
        ("GWU", "tempo", "Bant Tempo Brew"),
        ("WBG", "midrange", "Abzan Midrange Brew"),
    ]

    ARCH_TEMPLATES = {
        "aggro":    {"lands": 21, "tapped_cap": 4, "c_lo": 19, "c_mid": 7,  "c_hi": 0, "rem": 6, "burn": 4, "cnt": 0, "swp": 0, "drw": 1, "rmp": 0, "pmp": 2},
        "burn":     {"lands": 20, "tapped_cap": 4, "c_lo": 14, "c_mid": 4,  "c_hi": 0, "rem": 6, "burn": 12,"cnt": 0, "swp": 0, "drw": 2, "rmp": 0, "pmp": 2},
        "tempo":    {"lands": 22, "tapped_cap": 4, "c_lo": 14, "c_mid": 6,  "c_hi": 0, "rem": 6, "burn": 2, "cnt": 6, "swp": 0, "drw": 4, "rmp": 0, "pmp": 0},
        "midrange": {"lands": 24, "tapped_cap": 8, "c_lo": 8,  "c_mid": 12, "c_hi": 4, "rem": 8, "burn": 0, "cnt": 0, "swp": 0, "drw": 4, "rmp": 0, "pmp": 0},
        "ramp":     {"lands": 24, "tapped_cap": 8, "c_lo": 6,  "c_mid": 8,  "c_hi": 8, "rem": 5, "burn": 0, "cnt": 0, "swp": 0, "drw": 2, "rmp": 7, "pmp": 0},
        "control":  {"lands": 25, "tapped_cap": 8, "c_lo": 2,  "c_mid": 5,  "c_hi": 5, "rem": 9, "burn": 0, "cnt": 6, "swp": 3, "drw": 5, "rmp": 0, "pmp": 0},
    }

    manifest = []
    for fmt in BREW_FORMATS:
        rng = random.Random(int(hashlib.sha256(f"brews-v1-{fmt}".encode()).hexdigest()[:8], 16))
        fmt_cards = [c for nm, c in cards_meta.items() if is_card_legal(nm, fmt, fmt_rules, card_sets, card_rarities)]
        fmt_duals = [d for d in dual_lands_all if is_card_legal(d["name"], fmt, fmt_rules, card_sets, card_rarities)]
        fmt_used_counts = Counter()
        fmt_brews_nb = list(existing_nonbasics.get(fmt, []))

        brew_dir = os.path.join(LADDER_BREWS, fmt)
        os.makedirs(brew_dir, exist_ok=True)
        # Clear any stale brews in this dir
        for old_f in os.listdir(brew_dir):
            if old_f.endswith(".dck"):
                os.remove(os.path.join(brew_dir, old_f))

        for idx, (col_str, arch, title) in enumerate(BLUEPRINTS):
            cset = set(col_str)
            tpl = ARCH_TEMPLATES[arch]
            target_lands = tpl["lands"]
            target_spells = 60 - target_lands

            eligible = [c for c in fmt_cards if c["colors"].issubset(cset)]

            def pick_bucket(pred, qty_needed, picked_map):
                cands = [c for c in eligible if pred(c) and c["name"] not in picked_map]
                # Score with diversity penalty for already-used brew cards and slight randomness
                cands.sort(
                    key=lambda c: c["score"] - 0.35 * fmt_used_counts[c["name"]] + rng.uniform(-0.45, 0.45),
                    reverse=True,
                )
                added = 0
                for c in cands[:24]:
                    if added >= qty_needed:
                        break
                    copies = min(4 if c["mv"] <= 3 else (3 if c["mv"] <= 4 else 2), qty_needed - added)
                    if copies <= 0:
                        continue
                    picked_map[c["name"]] = copies
                    added += copies
                return added

            picked = {}
            pick_bucket(lambda c: c["is_creature"] and c["mv"] <= 2, tpl["c_lo"], picked)
            pick_bucket(lambda c: c["is_creature"] and c["mv"] in (3, 4), tpl["c_mid"], picked)
            pick_bucket(lambda c: c["is_creature"] and c["mv"] >= 5, tpl["c_hi"], picked)
            if tpl["rmp"]:
                pick_bucket(lambda c: c["is_ramp"] and c["mv"] <= 3, tpl["rmp"], picked)
            if tpl["swp"]:
                pick_bucket(lambda c: c["is_sweeper"], tpl["swp"], picked)
            if tpl["cnt"]:
                pick_bucket(lambda c: c["is_counter"] and c["mv"] <= 3, tpl["cnt"], picked)
            if tpl["burn"]:
                pick_bucket(lambda c: c["is_burn"] and c["mv"] <= 3, tpl["burn"], picked)
            if tpl["rem"]:
                pick_bucket(lambda c: c["is_removal"] and c["mv"] <= 4, tpl["rem"], picked)
            if tpl["drw"]:
                pick_bucket(lambda c: c["is_draw"] and c["mv"] <= 4, tpl["drw"], picked)
            if tpl["pmp"]:
                pick_bucket(lambda c: c["is_pump"] and c["mv"] <= 3, tpl["pmp"], picked)

            # Top up or trim spells to exact target_spells
            cur_spells = sum(picked.values())
            if cur_spells < target_spells:
                pick_bucket(lambda c: c["mv"] <= 4, target_spells - cur_spells, picked)
            cur_spells = sum(picked.values())
            if cur_spells < target_spells:
                pick_bucket(lambda c: True, target_spells - cur_spells, picked)
            # Trim excess if any
            while sum(picked.values()) > target_spells:
                drop = max(picked.keys(), key=lambda nm: (cards_meta[nm]["mv"], picked[nm]))
                if picked[drop] > 1:
                    picked[drop] -= 1
                else:
                    del picked[drop]

            # Build Karsten manabase proportional to early-weighted color pip demand
            pip_demand = {col: 1.5 for col in col_str}
            for nm, cnt in picked.items():
                cm = cards_meta[nm]
                ef = 1.35 if cm["mv"] <= 2 else (1.15 if cm["mv"] == 3 else 1.0)
                for col in col_str:
                    p = cm["pips"].get(col, 0)
                    if p > 0:
                        pip_demand[col] += cnt * p * ef

            lands = Counter()
            tapped_used = 0
            if len(cset) >= 2:
                # Choose dual lands whose produced colors overlap at least 2 of our deck colors
                good_duals = [d for d in fmt_duals if len(d["produces"] & cset) >= 2]
                good_duals.sort(key=lambda d: (d["tapped"], -len(d["produces"] & cset), fmt_used_counts[d["name"]], rng.random()))
                max_duals = min(target_lands - len(cset) * 2, 8 if len(cset) == 2 else 12)
                duals_added = 0
                for d in good_duals:
                    if duals_added >= max_duals:
                        break
                    if d["tapped"] and tapped_used >= tpl["tapped_cap"]:
                        continue
                    add = min(4, max_duals - duals_added)
                    if d["tapped"]:
                        add = min(add, tpl["tapped_cap"] - tapped_used)
                    if add <= 0:
                        continue
                    lands[d["name"]] += add
                    duals_added += add
                    if d["tapped"]:
                        tapped_used += add

            rem_basics = target_lands - sum(lands.values())
            tot_demand = sum(pip_demand.values())
            allocated = 0
            for i_c, col in enumerate(col_str):
                if i_c == len(col_str) - 1:
                    n_b = rem_basics - allocated
                else:
                    n_b = max(1, int(round(rem_basics * (pip_demand[col] / tot_demand))))
                    n_b = min(n_b, rem_basics - allocated - (len(col_str) - 1 - i_c))
                if n_b > 0:
                    lands[BASICS[col]] += n_b
                    allocated += n_b

            main_entries = []
            for nm, cnt in sorted(picked.items(), key=lambda kv: (cards_meta[kv[0]]["mv"], kv[0])):
                sc, num = printing_for(nm, views, fmt, fmt_rules, card_printings)
                main_entries.append((cnt, f"{sc}:{num}", nm))
                fmt_used_counts[nm] += 1
            for nm, cnt in sorted(lands.items()):
                sc, num = printing_for(nm, views, fmt, fmt_rules, card_printings)
                main_entries.append((cnt, f"{sc}:{num}", nm))

            assert sum(x[0] for x in main_entries) == 60, f"Brew main != 60 for {fmt}/{col_str}/{arch}"
            actual_colors = colors_of_cards(main_entries, views)
            sb_entries = build_legal_sideboard(
                fmt, actual_colors, main_entries, verified, views, fmt_rules, card_sets, card_rarities, card_printings
            )
            slug = f"brew-{idx + 1:02d}-{col_str.lower()}-{arch}"
            out_path = os.path.join(brew_dir, f"{slug}.dck")
            write_dck(out_path, title, main_entries, sb_entries, views, fmt, fmt_rules, card_printings)
            manifest.append({
                "id": f"{fmt}-{slug}",
                "format": fmt,
                "deck": f"brews/{fmt}/{slug}.dck",
                "deckName": title,
                "colors": actual_colors,
                "archetype": arch,
                "tier": "brew",
                "kind": "brew",
            })

    with open(os.path.join(LADDER_BREWS, "index.json"), "w", encoding="utf-8") as f:
        json.dump({"version": 1, "brews": manifest}, f, indent=2, ensure_ascii=False)
        f.write("\n")
    print(f"Generated {len(manifest)} procedural format-legal FNM brews in data/ladder/brews/")
    return manifest


def enrich_sideboard_plans(playbooks, views):
    """Ensures every Constructed deck in playbooks.json has valid, balanced plans across all 5 matchup classes:
    vs_aggro, vs_control, vs_graveyard, vs_midrange, vs_artifacts_enchantments.
    """
    TAG_SIGNALS = {
        "vs_aggro": (
            "lifelink", "gain", "all creatures", "deals 2 damage to each", "deals 3 damage to each",
            "tapped", "smite", "push", "stab", "bolt", "helix", "pyroclasm", "anger", "authority",
            "portable hole", "weather the storm", "moment's peace", "electrickery", "fiery cannonade",
            "suffocating fumes", "cut down", "swords to plowshares", "path to exile", "torch the tower",
        ),
        "vs_control": (
            "counter target", "duress", "thoughtseize", "pilfer", "go blank", "negate", "disdainful",
            "mystical dispute", "flusterstorm", "pyroblast", "red elemental", "veil of summer",
            "dovin's veto", "roiling vortex", "sunspine lynx", "blood moon", "spell pierce", "dispel",
        ),
        "vs_graveyard": (
            "graveyard", "rest in peace", "leyline of the void", "nihil spellbomb", "relic of progenitus",
            "tormod's crypt", "unlicensed hearse", "soul-guide lantern", "grafdigger", "faerie macabre",
            "scavenging ooze", "keen-eyed curator", "strategic betrayal", "surgical extraction", "endurance",
            "ghost vacuum",
        ),
        "vs_artifacts_enchantments": (
            "artifact", "enchantment", "abrade", "disenchant", "pick your poison", "wear // tear",
            "stony silence", "dust to dust", "cast into the fire", "smash to smithereens", "gorilla shaman",
            "force of vigor", "nature's claim", "reclamation sage", "knight of autumn", "withering torment",
            "feed the swarm", "pawpatch formation", "get lost", "destroy evil", "deglamer", "gleeful sabotage",
            "revoke existence", "naturalize", "meltdown", "hurkyl's recall", "annul", "back to nature",
        ),
        "vs_midrange": (
            "destroy target creature", "exile target", "get lost", "go for the throat", "cast down",
            "dismember", "bitter triumph", "hero's downfall", "scorching dragonfire", "rending volley",
            "sheoldred", "chainer's edict", "diabolic edict", "snuff out", "disdainful stroke",
            "mystical dispute", "stock up", "deadly cover-up", "extinction event", "wrath of god",
            "day of judgment", "damping sphere", "pithing needle",
        ),
    }

    def card_matches(card, tag):
        low = card.lower()
        v = views.get(card, {})
        rules = " ".join(v.get("rules") or []).lower()
        blob = low + " " + rules
        return any(sig in blob for sig in TAG_SIGNALS[tag])

    def deck_path_for_pb(pb_key):
        rel = pb_key[len("ladder/"):] if pb_key.startswith("ladder/") else pb_key
        p = os.path.join(LADDER_DECKS, rel + ".dck")
        if os.path.exists(p):
            return p
        parts = rel.split("/", 1)
        if len(parts) == 2 and parts[1].startswith("ladder-"):
            alt = os.path.join(LADDER_DECKS, parts[0], parts[1][len("ladder-"):] + ".dck")
            if os.path.exists(alt):
                return alt
        return None

    updated_decks = 0
    for pb_key, pb in list(playbooks.get("decks", {}).items()):
        fmt = pb_key.split("/")[1] if pb_key.startswith("ladder/") else pb_key.split("/")[0]
        if fmt not in CONSTRUCTED_FORMATS:
            continue
        dpath = deck_path_for_pb(pb_key)
        if not dpath:
            continue
        _, main_e, sb_e = parse_dck(dpath)
        main_counts = Counter()
        for cnt, _, c in main_e:
            main_counts[c] += cnt
        sb_counts = Counter()
        for cnt, _, c in sb_e:
            sb_counts[c] += cnt
        if sum(sb_counts.values()) < 15:
            continue

        # Non-land maindeck cards eligible to trim
        nonland_main = [
            c for c in main_counts
            if "LAND" not in set(views.get(c, {}).get("cardTypes") or []) and c not in BASIC_TO_COLOR
        ]
        # Order trims from highest MV / least core (avoid trimming keyCards first)
        key_set = set(pb.get("keyCards") or [])
        nonland_main.sort(key=lambda c: (c in key_set, -(views.get(c, {}).get("manaValue") or 0), -main_counts[c], c))

        sb_map = pb.setdefault("sideboard", {})
        # Validate any existing plan entries so every in is in SB and every out is in main
        for tag in list(sb_map.keys()):
            plan = sb_map[tag]
            ins = {c: min(int(q), sb_counts.get(c, 0)) for c, q in (plan.get("in") or {}).items() if sb_counts.get(c, 0) > 0}
            outs = {c: min(int(q), main_counts.get(c, 0)) for c, q in (plan.get("out") or {}).items() if main_counts.get(c, 0) > 0}
            # Balance totals
            ti, to = sum(ins.values()), sum(outs.values())
            while ti > to and ins:
                k = next(iter(ins))
                ins[k] -= 1
                if ins[k] <= 0:
                    del ins[k]
                ti -= 1
            while to > ti and outs:
                k = next(iter(outs))
                outs[k] -= 1
                if outs[k] <= 0:
                    del outs[k]
                to -= 1
            if ti > 0:
                sb_map[tag] = {"in": ins, "out": outs}
            else:
                del sb_map[tag]

        for tag in ("vs_aggro", "vs_control", "vs_graveyard", "vs_midrange", "vs_artifacts_enchantments"):
            if tag in sb_map and sum(sb_map[tag]["in"].values()) > 0:
                continue
            matched_sb = [c for c in sb_counts if card_matches(c, tag)]
            if not matched_sb:
                # Pick highest-utility non-duplicate sideboard cards for this matchup
                matched_sb = [c for c in sb_counts if main_counts.get(c, 0) < 4][:2]
            ins = {}
            want = 0
            for c in matched_sb:
                if want >= 4:
                    break
                room = min(sb_counts[c], 4 - main_counts.get(c, 0), 4 - want)
                if room > 0:
                    ins[c] = room
                    want += room
            if want <= 0:
                continue
            # Pick cuts tailored to the matchup
            if tag == "vs_aggro":
                cut_order = sorted(nonland_main, key=lambda c: (c in key_set, -(views.get(c, {}).get("manaValue") or 0), "duress" not in c.lower() and "thoughtseize" not in c.lower(), c))
            elif tag == "vs_control":
                cut_order = sorted(nonland_main, key=lambda c: (c in key_set, not card_matches(c, "vs_aggro"), views.get(c, {}).get("manaValue") or 0, c))
            else:
                cut_order = list(nonland_main)
            outs = {}
            rem = want
            for c in cut_order:
                if rem <= 0:
                    break
                if c in ins:
                    continue
                take = min(main_counts[c], 2 if main_counts[c] >= 3 else 1, rem)
                if take > 0:
                    outs[c] = take
                    rem -= take
            if rem > 0:
                # Trim ins down to match outs
                need = want - rem
                new_ins = {}
                acc = 0
                for c, q in ins.items():
                    if acc >= need:
                        break
                    t = min(q, need - acc)
                    if t > 0:
                        new_ins[c] = t
                        acc += t
                ins = new_ins
            if sum(ins.values()) > 0 and sum(ins.values()) == sum(outs.values()):
                sb_map[tag] = {"in": ins, "out": outs}
        updated_decks += 1
    return updated_decks


def main():
    verified = {line.strip() for line in open(VERIFIED_PATH, encoding="utf-8") if line.strip()}
    opener = gzip.open if VIEWS_PATH.endswith(".gz") else open
    with opener(VIEWS_PATH, "rt", encoding="utf-8") as f:
        views = json.load(f)
    fmt_rules, card_sets, card_rarities, card_printings = load_legality_index()

    # 1. Check curated DECKS + MODERN_BUDGET_DECKS
    all_curated = list(DECKS) + list(MODERN_BUDGET_DECKS)
    missing = []
    for fmt, slug, name, tier, arch, profile, tagline, main_cards, sb_cards, _ in all_curated:
        for _, card in main_cards + sb_cards:
            if card not in verified:
                missing.append((fmt, slug, card, "not in verified.txt"))
            elif card not in BASIC_PRINTINGS and card not in views:
                missing.append((fmt, slug, card, "not in views.json"))
            elif not is_card_legal(card, fmt, fmt_rules, card_sets, card_rarities):
                missing.append((fmt, slug, card, f"illegal in {fmt}"))
    if missing:
        for m in missing:
            print("MISSING/ILLEGAL:", m)
        sys.exit(1)

    playbooks = json.load(open(BASE_PLAYBOOKS, encoding="utf-8"))

    # 2. Migrate all school decks from data/career/campaigns/decks/<fmt>/ into data/ladder/decks/<fmt>/
    migrated = 0
    for fmt in ALL_FORMATS:
        src_dir = os.path.join(CAREER_DECKS, fmt)
        dst_dir = os.path.join(LADDER_DECKS, fmt)
        os.makedirs(dst_dir, exist_ok=True)
        if not os.path.isdir(src_dir):
            continue
        for fn in sorted(os.listdir(src_dir)):
            if not fn.endswith(".dck"):
                continue
            if fmt == "modern" and fn.startswith("ladder-"):
                continue
            src_path = os.path.join(src_dir, fn)
            name, main_e, sb_e = parse_dck(src_path)
            # Fix pauper/meta-golgari-garden.dck (61 -> 60 cards: 9 Swamp -> 8 Swamp)
            if fmt == "pauper" and fn == "meta-golgari-garden.dck" and sum(x[0] for x in main_e) == 61:
                main_e = [(cnt - 1 if c == "Swamp" and cnt == 9 else cnt, cn, c) for cnt, cn, c in main_e]
            # Fix any unverified cards cleanly
            main_e, sb_e = clean_unverified_in_deck(
                fmt, main_e, sb_e, verified, views, fmt_rules, card_sets, card_rarities, card_printings
            )
            # Ensure every 60-card Constructed deck has a legal 15-card sideboard
            if fmt in CONSTRUCTED_FORMATS and sum(x[0] for x in sb_e) != 15:
                cols = colors_of_cards(main_e, views)
                sb_e = build_legal_sideboard(
                    fmt, cols, main_e, verified, views, fmt_rules, card_sets, card_rarities, card_printings
                )
            write_dck(os.path.join(dst_dir, fn), name, main_e, sb_e, views, fmt, fmt_rules, card_printings)
            migrated += 1
    print(f"Migrated and cleaned {migrated} school decks into data/ladder/decks/")

    # 3. Write curated Gen 2 ladder decks + Modern budget decks into data/ladder/decks/<fmt>/
    for fmt, slug, name, tier, arch, profile, tagline, main_cards, sb_cards, extra in all_curated:
        main_total = sum(c for c, _ in main_cards)
        sb_total = sum(c for c, _ in sb_cards)
        assert main_total == 60, f"{fmt}/{slug} main={main_total}"
        assert sb_total == 15, f"{fmt}/{slug} sb={sb_total}"

        out_dir = os.path.join(LADDER_DECKS, fmt)
        os.makedirs(out_dir, exist_ok=True)
        out_path = os.path.join(out_dir, f"{slug}.dck")
        write_dck(out_path, name, main_cards, sb_cards, views, fmt, fmt_rules, card_printings)

        pb_id = f"ladder/{fmt}/{slug}"
        pb = {
            "profile": profile,
            "archetype": arch,
            "tier": tier,
            "tagline": tagline,
        }
        pb.update(extra)
        playbooks["decks"][pb_id] = pb

    # 4. Ingest unused verified meta-decks from Mage.Web.Client/public/meta-decks/
    ingested = 0
    for src_fn, fmt, slug, kind, arch in INGEST_META_DECKS:
        src_path = os.path.join(META_DECKS_DIR, src_fn)
        if not os.path.exists(src_path):
            print("WARN: missing meta-deck", src_fn)
            continue
        name, main_e, sb_e = parse_dck(src_path)
        main_e, sb_e = clean_unverified_in_deck(
            fmt, main_e, sb_e, verified, views, fmt_rules, card_sets, card_rarities, card_printings
        )
        if fmt in CONSTRUCTED_FORMATS and sum(x[0] for x in sb_e) != 15:
            cols = colors_of_cards(main_e, views)
            sb_e = build_legal_sideboard(
                fmt, cols, main_e, verified, views, fmt_rules, card_sets, card_rarities, card_printings
            )
        out_path = os.path.join(LADDER_DECKS, fmt, f"{slug}.dck")
        write_dck(out_path, name, main_e, sb_e, views, fmt, fmt_rules, card_printings)
        pb_id = f"ladder/{fmt}/{slug}"
        if pb_id not in playbooks["decks"]:
            top_cards = [
                c for _, _, c in main_e
                if c not in BASIC_TO_COLOR and "LAND" not in set(views.get(c, {}).get("cardTypes") or [])
            ][:4]
            playbooks["decks"][pb_id] = {
                "profile": arch if arch in playbooks.get("profiles", {}) else "midrange",
                "archetype": arch,
                "tier": "meta" if kind == "tier1" else kind,
                "tagline": f"{name} ({fmt.title()} {arch})",
                "keyCards": top_cards,
            }
        ingested += 1
    print(f"Ingested {ingested} verified meta-decks into data/ladder/decks/")

    # 5. Collect non-basic sets for brew overlap awareness, then generate 30 brews per Constructed priority format
    existing_nonbasics = defaultdict(list)
    for fmt in BREW_FORMATS:
        fdir = os.path.join(LADDER_DECKS, fmt)
        for fn in sorted(os.listdir(fdir)):
            if not fn.endswith(".dck"):
                continue
            _, main_e, _ = parse_dck(os.path.join(fdir, fn))
            existing_nonbasics[fmt].append({c for _, _, c in main_e if c not in BASIC_TO_COLOR})
    generate_brews(verified, views, fmt_rules, card_sets, card_rarities, card_printings, existing_nonbasics)

    # 6. Ensure every Constructed deck in data/ladder/decks/ has a playbook entry with all 5 sideboard plans
    for fmt in CONSTRUCTED_FORMATS:
        fdir = os.path.join(LADDER_DECKS, fmt)
        for fn in sorted(os.listdir(fdir)):
            if not fn.endswith(".dck"):
                continue
            stem = os.path.splitext(fn)[0]
            # Check both ladder/<fmt>/<stem> and <fmt>/<stem>
            if f"ladder/{fmt}/{stem}" not in playbooks["decks"] and f"{fmt}/{stem}" not in playbooks["decks"]:
                dname, main_e, _ = parse_dck(os.path.join(fdir, fn))
                top_cards = [
                    c for _, _, c in main_e
                    if c not in BASIC_TO_COLOR and "LAND" not in set(views.get(c, {}).get("cardTypes") or [])
                ][:4]
                playbooks["decks"][f"{fmt}/{stem}"] = {
                    "profile": "midrange",
                    "archetype": "midrange",
                    "tagline": f"{dname} ({fmt.title()})",
                    "keyCards": top_cards,
                }

    n_sb = enrich_sideboard_plans(playbooks, views)
    os.makedirs(os.path.dirname(OUT_PLAYBOOKS), exist_ok=True)
    with open(OUT_PLAYBOOKS, "w", encoding="utf-8") as f:
        json.dump(playbooks, f, indent=2, ensure_ascii=False)
        f.write("\n")

    print(f"Wrote {len(all_curated)} curated decks + {migrated} migrated + {ingested} meta-decks and enriched {n_sb} Constructed playbooks -> data/ladder/playbooks.json")


if __name__ == "__main__":
    main()
