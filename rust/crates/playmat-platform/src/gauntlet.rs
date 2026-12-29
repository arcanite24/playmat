//! Pure-Rust Gauntlet run engine (`CareerGauntlet.java` port), persisted in `career.db`'s `runs`
//! and `stats` tables with full schema parity for existing Java run rows.

use crate::career_content::{combine_twists, CareerData};
use crate::catalog::Catalog;
use crate::limited::{
    bot_pick_index, build_pair_limited_deck, generate_booster, rank_color_pairs, LimitedCard, SeededRng,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::sqlite::SqlitePool;
use sqlx::Row;
use std::collections::{HashMap, HashSet};

pub const KIND: &str = "gauntlet";
pub const MODE_MAP: &str = "map";
pub const MODE_BOSS_RUSH: &str = "bossrush";
pub const MODE_ENDLESS: &str = "endless";
const MODE_CLASSIC: &str = "classic";
pub const MAX_ASCENSION: i64 = 10;

const FIGHT: &str = "fight";
const ELITE: &str = "elite";
const BOSS: &str = "boss";
const SHOP: &str = "shop";
const REST: &str = "rest";
const EVENT: &str = "event";

const SEED_LETTERS: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

const BASIC_NAMES: &[&str] = &[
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
    "Snow-Covered Wastes",
];

fn basic_for_color(c: char) -> &'static str {
    match c {
        'W' => "Plains",
        'U' => "Island",
        'B' => "Swamp",
        'R' => "Mountain",
        _ => "Forest",
    }
}

fn color_name(c: char) -> &'static str {
    match c {
        'W' => "White",
        'U' => "Blue",
        'B' => "Black",
        'R' => "Red",
        _ => "Green",
    }
}

fn is_basic(name: &str) -> bool {
    BASIC_NAMES.contains(&name)
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RunCard {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub set_code: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub card_number: Option<String>,
    pub amount: i64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct OfferOption {
    pub id: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    pub cards: Vec<RunCard>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub price: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Offer {
    pub kind: String,
    pub pick: usize,
    pub options: Vec<OfferOption>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub node: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub event: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub round: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub draft_pick: Option<i64>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct MapNode {
    pub id: String,
    pub row: usize,
    #[serde(rename = "type")]
    pub node_type: String,
    pub opponent: usize,
    pub links: Vec<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RunData {
    pub colors: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub commander: Option<RunCard>,
    pub deck: Vec<RunCard>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub offer: Option<Offer>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mode: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub variant: Option<String>,
    pub plane_chase: bool,
    pub seed: u64,
    pub ascension: i64,
    pub run_coins: i64,
    pub wounds: i64,
    pub relics: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub map: Option<Vec<Vec<MapNode>>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub at: Option<String>,
    pub cleared: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cube_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cube_cards: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub set_code: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub draft: Option<Value>,
}

#[derive(Clone, Debug)]
struct RunRow {
    id: String,
    started: i64,
    ended: Option<i64>,
    state: String,
    wins: i64,
    losses: i64,
    data: RunData,
}

/// Deterministic simple PRNG (matching seeded reproducibility per run + purpose).
fn seeded_rng(seed: u64, purpose: &str) -> SeededRng {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in purpose.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    SeededRng::new(seed.wrapping_mul(1_000_003).wrapping_add(h))
}

fn shuffle<T>(slice: &mut [T], rng: &mut SeededRng) {
    for i in (1..slice.len()).rev() {
        let j = rng.gen_range(i + 1);
        slice.swap(i, j);
    }
}

pub fn seed_code(seed: u64) -> String {
    let mut value = seed & 0xFFFFFFFFFF;
    let mut out = String::with_capacity(9);
    for i in 0..8 {
        out.push(SEED_LETTERS[(value % 32) as usize] as char);
        value /= 32;
        if i == 3 {
            out.push('-');
        }
    }
    out
}

pub fn parse_seed(code: &str) -> Option<u64> {
    let clean: String = code.trim().to_ascii_uppercase().chars().filter(|&c| c != '-' && c != ' ').collect();
    if clean.len() != 8 {
        return None;
    }
    let mut value: u64 = 0;
    for ch in clean.bytes().rev() {
        let digit = SEED_LETTERS.iter().position(|&b| b == ch)?;
        value = value * 32 + digit as u64;
    }
    Some(value)
}

fn rules_entry_coins(g: &Value) -> i64 {
    g.get("entryCoins").and_then(Value::as_i64).unwrap_or(50)
}

fn rules_max_wins(g: &Value) -> i64 {
    g.get("maxWins").and_then(Value::as_i64).unwrap_or(8)
}

fn rules_start_packs(g: &Value) -> usize {
    g.get("startPacks").and_then(Value::as_u64).unwrap_or(3) as usize
}

fn rules_pick_start(g: &Value) -> usize {
    g.get("pickStart").and_then(Value::as_u64).unwrap_or(2) as usize
}

fn rules_bundle_size(g: &Value) -> usize {
    g.get("bundleSize").and_then(Value::as_u64).unwrap_or(4) as usize
}

fn rules_bundles(g: &Value) -> usize {
    g.get("bundles").and_then(Value::as_u64).unwrap_or(3) as usize
}

fn rules_map_i64(g: &Value, key: &str, default: i64) -> i64 {
    g.get("map").and_then(|m| m.get(key)).and_then(Value::as_i64).unwrap_or(default)
}

fn default_modes() -> Value {
    json!([
        {"id": "map", "name": "The map", "text": "A branching route: fights, elites, shops, rests and events up to the last boss."},
        {"id": "bossrush", "name": "Boss rush", "text": "Every ladder opponent back to back with one deck. No bundles."},
        {"id": "endless", "name": "Endless", "text": "Opponents that keep getting tougher until you lose. Score is your wins."},
    ])
}

fn default_variants() -> Value {
    json!([
        {"id": "jumpstart", "name": "Jumpstart", "text": "Two of three themed 20-card packs."},
        {"id": "pauper", "name": "Pauper", "text": "Packs of commons only, from Jumpstart and Core Set 2021."},
        {"id": "singleton", "name": "Singleton", "text": "Highlander packs: one copy of every card, any rarity."},
        {"id": "cube", "name": "Cube", "text": "Packs cut from a cube uploaded to this server."},
        {"id": "draft", "name": "Draft", "text": "Draft three packs against seven bots, then run the deck."},
        {"id": "commander", "name": "Commanders of the Spire", "text": "Draft a Legendary Commander with a signature Command Relic and two color-matched singleton packs. Elites are 3-player skirmishes."},
    ])
}

fn is_fight(node_type: &str) -> bool {
    node_type == FIGHT || node_type == ELITE || node_type == BOSS
}

fn find_node<'a>(data: &'a RunData, id: Option<&str>) -> Option<&'a MapNode> {
    let id = id?;
    for row in data.map.as_ref()? {
        for n in row {
            if n.id == id {
                return Some(n);
            }
        }
    }
    None
}

fn current_row(data: &RunData) -> isize {
    find_node(data, data.at.as_deref()).map(|n| n.row as isize).unwrap_or(-1)
}

fn open_choices(data: &RunData) -> Vec<String> {
    if data.offer.is_some() {
        return Vec::new();
    }
    let Some(map) = data.map.as_ref().filter(|m| !m.is_empty()) else {
        return Vec::new();
    };
    if data.at.is_none() {
        return map[0].iter().map(|n| n.id.clone()).collect();
    }
    if let Some(here) = find_node(data, data.at.as_deref()) {
        if data.cleared.contains(&here.id) {
            return here.links.clone();
        }
    }
    Vec::new()
}

fn roll_node_type(row: usize, rng: &mut SeededRng) -> &'static str {
    let roll = rng.gen_range(100);
    if row >= 2 && roll < 15 {
        ELITE
    } else if roll < 55 {
        FIGHT
    } else if roll < 75 {
        EVENT
    } else if row >= 2 && roll < 88 {
        SHOP
    } else if row >= 3 {
        REST
    } else if roll < 88 {
        EVENT
    } else {
        FIGHT
    }
}

fn generate_map(g: &Value, boss_count: usize, rng: &mut SeededRng) -> Vec<Vec<MapNode>> {
    let row_count = rules_map_i64(g, "rows", 6).max(2) as usize;
    let min_nodes = rules_map_i64(g, "minNodes", 2).max(1) as usize;
    let max_nodes = rules_map_i64(g, "maxNodes", 3).max(min_nodes as i64) as usize;
    let last = row_count - 1;
    let effective_boss_count = boss_count.max(2);

    let mut rows: Vec<Vec<MapNode>> = Vec::with_capacity(row_count);
    for r in 0..row_count {
        let count = if r == last { 1 } else { min_nodes + rng.gen_range(max_nodes - min_nodes + 1) };
        let mut nodes = Vec::with_capacity(count);
        let mut rest_placed = false;
        for i in 0..count {
            let ntype = if r == last {
                BOSS
            } else if r == 0 {
                FIGHT
            } else if r == last - 1 && !rest_placed {
                rest_placed = true;
                REST
            } else {
                roll_node_type(r, rng)
            };
            let opponent = if is_fight(ntype) {
                let top = (effective_boss_count - 2) as isize;
                let base = ((r as f32 * top as f32) / (last.saturating_sub(1).max(1) as f32)).round() as isize;
                let jitter = rng.gen_range(3) as isize - 1;
                let elite_bump = if ntype == ELITE { 1 } else { 0 };
                if r == last {
                    effective_boss_count - 1
                } else {
                    (base + jitter + elite_bump).clamp(0, top) as usize
                }
            } else {
                0
            };
            nodes.push(MapNode {
                id: format!("r{r}n{i}"),
                row: r,
                node_type: ntype.to_string(),
                opponent,
                links: Vec::new(),
            });
        }
        if r == last - 1 && nodes.len() > 1 {
            shuffle(&mut nodes, rng);
            for (i, n) in nodes.iter_mut().enumerate() {
                n.id = format!("r{r}n{i}");
            }
        }
        rows.push(nodes);
    }

    for r in 0..last {
        let a = rows[r].len();
        let b = rows[r + 1].len();
        let target_ids: Vec<String> = rows[r + 1].iter().map(|n| n.id.clone()).collect();
        for (i, node) in rows[r].iter_mut().enumerate() {
            let j = if a == 1 { 0 } else { ((i as f32 * (b - 1) as f32) / ((a - 1) as f32)).round() as usize };
            let id_j = target_ids[j].clone();
            if !node.links.contains(&id_j) {
                node.links.push(id_j);
            }
            if b > 1 && rng.gen_range(2) == 0 {
                let k = if j + 1 < b { j + 1 } else { j - 1 };
                let id_k = target_ids[k].clone();
                if !node.links.contains(&id_k) {
                    node.links.push(id_k);
                }
            }
        }
        for (j, id) in target_ids.iter().enumerate() {
            let reached = rows[r].iter().any(|n| n.links.contains(id));
            if !reached {
                let i = if b == 1 {
                    0
                } else {
                    (((j as f32 * (a - 1) as f32) / ((b - 1) as f32)).round() as usize).min(a - 1)
                };
                rows[r][i].links.push(id.clone());
            }
        }
        for n in &mut rows[r] {
            n.links.sort();
        }
    }
    rows
}

fn relic_by_id<'a>(g: &'a Value, id: &str) -> Option<&'a Value> {
    g.get("relics").and_then(Value::as_array)?.iter().find(|r| r.get("id").and_then(Value::as_str) == Some(id))
}

fn active_ascensions(g: &Value, level: i64) -> Vec<&Value> {
    g.get("ascension")
        .and_then(Value::as_array)
        .map(|arr| arr.iter().filter(|a| a.get("level").and_then(Value::as_i64).unwrap_or(99) <= level).collect())
        .unwrap_or_default()
}

fn has_run_rule(g: &Value, data: &RunData, rule: &str) -> bool {
    if active_ascensions(g, data.ascension).iter().any(|a| a.get("run").and_then(Value::as_str) == Some(rule)) {
        return true;
    }
    data.relics.iter().any(|rid| relic_by_id(g, rid).and_then(|r| r.get("run")).and_then(Value::as_str) == Some(rule))
}

fn wound_life(g: &Value, data: &RunData) -> i64 {
    let base = rules_map_i64(g, "woundLife", 2);
    if has_run_rule(g, data, "deepWounds") {
        base + 1
    } else {
        base
    }
}

fn shop_price(g: &Value, data: &RunData, base: i64) -> i64 {
    let mut p = base;
    if has_run_rule(g, data, "discount") {
        p = p * 3 / 4;
    }
    if has_run_rule(g, data, "markup") {
        p = p * 5 / 4;
    }
    p
}

fn mode_of(data: &RunData) -> &str {
    data.mode.as_deref().unwrap_or(MODE_CLASSIC)
}

fn roster_order(cd: &CareerData) -> Vec<&Value> {
    let mut ordered: Vec<&Value> = cd.opponents.iter().collect();
    ordered.sort_by(|a, b| {
        let ta = a.get("tier").and_then(Value::as_i64).unwrap_or(1);
        let tb = b.get("tier").and_then(Value::as_i64).unwrap_or(1);
        let ra = a.get("rival").is_some_and(Value::is_object);
        let rb = b.get("rival").is_some_and(Value::is_object);
        let da = a.get("raid").and_then(Value::as_bool).unwrap_or(false);
        let db = b.get("raid").and_then(Value::as_bool).unwrap_or(false);
        let ma = a.get("measured").and_then(Value::as_i64).unwrap_or(50);
        let mb = b.get("measured").and_then(Value::as_i64).unwrap_or(50);
        ta.cmp(&tb).then_with(|| ra.cmp(&rb)).then_with(|| da.cmp(&db)).then_with(|| mb.cmp(&ma))
    });
    ordered
}

pub struct ResolvedBoss {
    pub name: String,
    pub deck_spec: String,
    pub skill: i64,
    pub twists: Option<Value>,
    pub cover: Option<Value>,
    pub skirmish: bool,
    pub second_name: Option<String>,
    pub second_deck_spec: Option<String>,
}

fn boss_cover(cd: &CareerData, deck_spec: &str) -> Option<Value> {
    if let Some(id) = deck_spec.strip_prefix("roster:") {
        let opp = cd.find_opponent(id)?;
        return opp
            .get("cover")
            .filter(|v| v.is_object())
            .cloned()
            .or_else(|| opp.get("deck").and_then(Value::as_str).and_then(|d| cd.cover_of_deck(d)));
    }
    cd.cover_of_deck(deck_spec)
}

fn map_opponent(cd: &CareerData, data: &RunData, node: &MapNode) -> ResolvedBoss {
    let g = &cd.gauntlet;
    let bosses = g.get("bosses").and_then(Value::as_array).cloned().unwrap_or_default();
    let final_bosses = g.get("finalBosses").and_then(Value::as_array).cloned().unwrap_or_default();
    let cmd_bosses = g.get("commanderBosses").and_then(Value::as_array).cloned().unwrap_or_default();
    let is_commander = data.variant.as_deref() == Some("commander") && !cmd_bosses.is_empty();

    let (boss_val, skirmish, second_val) = if is_commander {
        let max_idx = cmd_bosses.len() - 1;
        let idx = if node.node_type == BOSS {
            max_idx
        } else {
            (node.opponent * max_idx.max(1) / bosses.len().max(1)).min(max_idx.saturating_sub(1))
        };
        let second = if node.node_type == ELITE && cmd_bosses.len() > 1 {
            let mut r = seeded_rng(data.seed, &format!("skirmish:{}", node.id));
            let sidx = (idx + 1 + r.gen_range(cmd_bosses.len() - 1)) % cmd_bosses.len();
            Some(cmd_bosses[sidx].clone())
        } else {
            None
        };
        (cmd_bosses[idx].clone(), second.is_some(), second)
    } else if node.node_type == BOSS && !final_bosses.is_empty() {
        let mut r = seeded_rng(data.seed, "final-boss");
        let idx = r.gen_range(final_bosses.len());
        (final_bosses[idx].clone(), false, None)
    } else if !bosses.is_empty() {
        (bosses[node.opponent % bosses.len()].clone(), false, None)
    } else {
        (json!({"name": "Gauntlet Guardian", "deck": "white-1.dck", "skill": 2}), false, None)
    };

    let name = boss_val.get("name").and_then(Value::as_str).unwrap_or("Boss").to_string();
    let deck_spec = boss_val.get("deck").and_then(Value::as_str).unwrap_or("white-1.dck").to_string();
    let mut skill = boss_val.get("skill").and_then(Value::as_i64).unwrap_or(2);
    let mut twists = boss_val.get("twists").filter(|v| v.is_object()).cloned();
    if node.node_type == ELITE {
        twists = combine_twists(twists.as_ref(), g.get("map").and_then(|m| m.get("eliteTwists")));
    }
    for asc in active_ascensions(g, data.ascension) {
        let target = asc.get("target").and_then(Value::as_str).unwrap_or("");
        if target == "all"
            || (target == "boss" && node.node_type == BOSS)
            || (target == "elite" && node.node_type == ELITE)
        {
            twists = combine_twists(twists.as_ref(), asc.get("twists"));
            skill += asc.get("skill").and_then(Value::as_i64).unwrap_or(0);
        }
    }
    for rid in &data.relics {
        if let Some(r) = relic_by_id(g, rid) {
            twists = combine_twists(twists.as_ref(), r.get("opponent"));
        }
    }
    let cover = boss_cover(cd, &deck_spec);
    ResolvedBoss {
        name,
        deck_spec,
        skill: skill.clamp(1, 10),
        twists,
        cover,
        skirmish,
        second_name: second_val.as_ref().and_then(|v| v.get("name").and_then(Value::as_str)).map(str::to_string),
        second_deck_spec: second_val.as_ref().and_then(|v| v.get("deck").and_then(Value::as_str)).map(str::to_string),
    }
}

fn line_opponent(cd: &CareerData, data: &RunData, wins: usize) -> ResolvedBoss {
    let g = &cd.gauntlet;
    let roster = roster_order(cd);
    let (name, deck_spec, mut skill, mut twists) = if !roster.is_empty() {
        let idx = wins % roster.len();
        let opp = roster[idx];
        let oid = opp.get("id").and_then(Value::as_str).unwrap_or("wren");
        let tier = opp.get("tier").and_then(Value::as_i64).unwrap_or(1);
        let tskill = cd.tier_info(tier).and_then(|t| t.get("skill").and_then(Value::as_i64)).unwrap_or(2);
        (
            opp.get("name").and_then(Value::as_str).unwrap_or("Boss").to_string(),
            format!("roster:{oid}"),
            opp.get("skill").and_then(Value::as_i64).unwrap_or(tskill),
            None,
        )
    } else {
        ("The Gatekeeper".to_string(), "white-1.dck".to_string(), 2, None)
    };
    let loop_count = if roster.is_empty() { 0 } else { (wins / roster.len()) as i64 };
    if mode_of(data) == MODE_ENDLESS && loop_count > 0 {
        let life_step = g.get("endless").and_then(|e| e.get("lifeStep")).and_then(Value::as_i64).unwrap_or(2);
        let card_every = g.get("endless").and_then(|e| e.get("cardEvery")).and_then(Value::as_i64).unwrap_or(2);
        let skill_step = g.get("endless").and_then(|e| e.get("skillStep")).and_then(Value::as_i64).unwrap_or(1);
        let max_skill = g.get("endless").and_then(|e| e.get("maxSkill")).and_then(Value::as_i64).unwrap_or(10);
        let mut tw = json!({"lifeBonus": life_step * loop_count});
        if card_every > 0 {
            let ec = loop_count / card_every;
            if ec > 0 {
                tw["extraCards"] = json!(ec);
            }
        }
        twists = combine_twists(twists.as_ref(), Some(&tw));
        skill = (skill + skill_step * loop_count).min(max_skill);
    }
    for asc in active_ascensions(g, data.ascension) {
        if asc.get("target").and_then(Value::as_str) == Some("all") {
            twists = combine_twists(twists.as_ref(), asc.get("twists"));
            skill += asc.get("skill").and_then(Value::as_i64).unwrap_or(0);
        }
    }
    for rid in &data.relics {
        if let Some(r) = relic_by_id(g, rid) {
            twists = combine_twists(twists.as_ref(), r.get("opponent"));
        }
    }
    let cover = boss_cover(cd, &deck_spec);
    ResolvedBoss {
        name,
        deck_spec,
        skill: skill.clamp(1, 10),
        twists,
        cover,
        skirmish: false,
        second_name: None,
        second_deck_spec: None,
    }
}

pub fn player_twists(cd: &CareerData, data: &RunData) -> Option<Value> {
    let g = &cd.gauntlet;
    let mut twists: Option<Value> = None;
    for rid in &data.relics {
        if let Some(r) = relic_by_id(g, rid) {
            twists = combine_twists(twists.as_ref(), r.get("you"));
        }
    }
    for asc in active_ascensions(g, data.ascension) {
        if asc.get("target").and_then(Value::as_str) == Some("you") {
            twists = combine_twists(twists.as_ref(), asc.get("twists"));
        }
    }
    if data.wounds > 0 {
        let edge = json!({"lifeBonus": -data.wounds * wound_life(g, data)});
        twists = combine_twists(twists.as_ref(), Some(&edge));
    }
    twists
}

fn boss_json(b: &ResolvedBoss, number: usize, beaten: bool, node_type: &str) -> Value {
    let mut obj = serde_json::Map::new();
    obj.insert("number".into(), json!(number));
    obj.insert("name".into(), json!(b.name));
    if let Some(c) = &b.cover {
        obj.insert("cover".into(), c.clone());
    }
    obj.insert("skill".into(), json!(b.skill));
    if let Some(tw) = &b.twists {
        obj.insert("twists".into(), tw.clone());
    }
    obj.insert("beaten".into(), json!(beaten));
    obj.insert("type".into(), json!(node_type));
    if b.skirmish {
        obj.insert("skirmish".into(), json!(true));
    }
    if let Some(sn) = &b.second_name {
        obj.insert("secondName".into(), json!(sn));
    }
    Value::Object(obj)
}

fn run_view(cd: &CareerData, row: &RunRow) -> Value {
    let g = &cd.gauntlet;
    let data = &row.data;
    let mode = mode_of(data);
    let max_wins = if mode == MODE_BOSS_RUSH { roster_order(cd).len().max(1) as i64 } else { rules_max_wins(g) };
    let deck_size: i64 = data.deck.iter().map(|c| c.amount).sum::<i64>() + i64::from(data.commander.is_some());
    let active = row.state == "active";
    let ascension_title = if data.ascension > 0 {
        g.get("ascension")
            .and_then(Value::as_array)
            .and_then(|arr| arr.iter().find(|a| a.get("level").and_then(Value::as_i64) == Some(data.ascension)))
            .and_then(|a| a.get("title").and_then(Value::as_str))
            .map(str::to_string)
    } else {
        None
    };
    let relics_view: Vec<Value> = data.relics.iter().filter_map(|id| relic_by_id(g, id).cloned()).collect();

    let mut next_boss: Option<Value> = None;
    let mut bosses_view: Vec<Value> = Vec::new();
    let mut map_view: Option<Value> = None;
    let mut choices_view: Vec<String> = Vec::new();

    match mode {
        MODE_CLASSIC => {
            if let Some(list) = g.get("bosses").and_then(Value::as_array) {
                for (i, bv) in list.iter().enumerate() {
                    let b = ResolvedBoss {
                        name: bv.get("name").and_then(Value::as_str).unwrap_or("Boss").to_string(),
                        deck_spec: bv.get("deck").and_then(Value::as_str).unwrap_or("white-1.dck").to_string(),
                        skill: bv.get("skill").and_then(Value::as_i64).unwrap_or(2),
                        twists: bv.get("twists").filter(|v| v.is_object()).cloned(),
                        cover: bv.get("deck").and_then(Value::as_str).and_then(|d| boss_cover(cd, d)),
                        skirmish: false,
                        second_name: None,
                        second_deck_spec: None,
                    };
                    bosses_view.push(boss_json(&b, i + 1, (i as i64) < row.wins, BOSS));
                }
            }
            if active && (row.wins as usize) < bosses_view.len() && data.offer.is_none() {
                next_boss = Some(bosses_view[row.wins as usize].clone());
            }
        }
        MODE_MAP => {
            let open: HashSet<String> = open_choices(data).into_iter().collect();
            let cur_row = current_row(data);
            if let Some(map) = &data.map {
                let mut rows_json = Vec::with_capacity(map.len());
                for r in map {
                    let mut rj = Vec::with_capacity(r.len());
                    for n in r {
                        let st = if data.cleared.contains(&n.id) {
                            "cleared"
                        } else if data.at.as_deref() == Some(n.id.as_str()) {
                            "here"
                        } else if open.contains(&n.id) {
                            "open"
                        } else if (n.row as isize) <= cur_row {
                            "missed"
                        } else {
                            "ahead"
                        };
                        let mut nj = json!({
                            "id": n.id,
                            "row": n.row,
                            "type": n.node_type,
                            "links": n.links,
                            "state": st,
                        });
                        if is_fight(&n.node_type) {
                            let opp = map_opponent(cd, data, n);
                            nj["opponent"] = boss_json(&opp, n.row + 1, data.cleared.contains(&n.id), &n.node_type);
                        }
                        rj.push(nj);
                    }
                    rows_json.push(Value::Array(rj));
                }
                map_view = Some(Value::Array(rows_json));
            }
            if active {
                choices_view = open_choices(data);
                if let Some(here) = find_node(data, data.at.as_deref()) {
                    if is_fight(&here.node_type) && !data.cleared.contains(&here.id) && data.offer.is_none() {
                        let opp = map_opponent(cd, data, here);
                        next_boss = Some(boss_json(&opp, here.row + 1, false, &here.node_type));
                    }
                }
            }
        }
        _ => {
            let roster_len = roster_order(cd).len();
            let limit = if active { row.wins as usize + 1 } else { row.wins as usize };
            for i in 0..limit {
                if mode == MODE_BOSS_RUSH && roster_len > 0 && i >= roster_len {
                    break;
                }
                let opp = line_opponent(cd, data, i);
                let ntype = if roster_len > 0 && i + 1 == roster_len { BOSS } else { FIGHT };
                bosses_view.push(boss_json(&opp, i + 1, (i as i64) < row.wins, ntype));
            }
            if active && (row.wins as usize) < bosses_view.len() && data.offer.is_none() {
                next_boss = Some(bosses_view[row.wins as usize].clone());
            }
        }
    }

    let mut out = json!({
        "id": row.id,
        "state": row.state,
        "wins": row.wins,
        "losses": row.losses,
        "maxWins": max_wins,
        "colors": data.colors,
        "deck": data.deck,
        "deckSize": deck_size,
        "bosses": bosses_view,
        "started": row.started,
        "mode": mode,
        "variant": data.variant.as_deref().unwrap_or("jumpstart"),
        "planeChase": data.plane_chase,
        "ascension": data.ascension,
        "runCoins": data.run_coins,
        "wounds": data.wounds,
        "woundLife": wound_life(g, data),
        "relics": relics_view,
        "choices": choices_view,
    });
    if let Some(cmd) = &data.commander {
        out["commander"] = serde_json::to_value(cmd).unwrap_or(Value::Null);
    }
    if let Some(off) = &data.offer {
        out["offer"] = serde_json::to_value(off).unwrap_or(Value::Null);
    }
    if let Some(nb) = next_boss {
        out["next"] = nb;
    }
    if let Some(ended) = row.ended {
        out["ended"] = json!(ended);
    }
    if data.mode.is_some() {
        out["seed"] = json!(seed_code(data.seed));
    }
    if let Some(t) = ascension_title {
        out["ascensionTitle"] = json!(t);
    }
    if let Some(at) = &data.at {
        out["at"] = json!(at);
    }
    if let Some(mv) = map_view {
        out["map"] = mv;
    }
    out
}

fn load_row_from_db(r: &sqlx::sqlite::SqliteRow) -> Option<RunRow> {
    let raw_data: String = r.try_get(6).ok()?;
    let data: RunData = serde_json::from_str(&raw_data).ok()?;
    Some(RunRow {
        id: r.try_get(0).ok()?,
        started: r.try_get(1).ok()?,
        ended: r.try_get(2).ok().flatten(),
        state: r.try_get(3).ok()?,
        wins: r.try_get(4).ok()?,
        losses: r.try_get(5).ok()?,
        data,
    })
}

async fn save_row(pool: &SqlitePool, user_key: &str, row: &RunRow) -> Result<(), String> {
    let serialized = serde_json::to_string(&row.data).map_err(|e| e.to_string())?;
    sqlx::query(
        "INSERT OR REPLACE INTO runs (id, user, kind, started, ended, state, wins, losses, data) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&row.id)
    .bind(user_key)
    .bind(KIND)
    .bind(row.started)
    .bind(row.ended)
    .bind(&row.state)
    .bind(row.wins)
    .bind(row.losses)
    .bind(serialized)
    .execute(pool)
    .await
    .map_err(|e| e.to_string())?;
    Ok(())
}

async fn active_run_row(pool: &SqlitePool, user_key: &str) -> Result<RunRow, String> {
    let row = sqlx::query(
        "SELECT id, started, ended, state, wins, losses, data FROM runs \
         WHERE user = ? AND kind = ? AND state = 'active' ORDER BY started DESC LIMIT 1",
    )
    .bind(user_key)
    .bind(KIND)
    .fetch_optional(pool)
    .await
    .map_err(|e| e.to_string())?
    .ok_or_else(|| "You have no gauntlet run going.".to_string())?;
    load_row_from_db(&row).ok_or_else(|| "Active gauntlet run could not be read.".to_string())
}

async fn ascension_open(pool: &SqlitePool, user_key: &str) -> i64 {
    sqlx::query_scalar::<_, i64>("SELECT value FROM stats WHERE user = ? AND counter = 'gauntlet_ascension_cleared'")
        .bind(user_key)
        .fetch_optional(pool)
        .await
        .ok()
        .flatten()
        .unwrap_or(0)
        .clamp(0, MAX_ASCENSION)
}

async fn max_stat_tx(tx: &mut sqlx::SqliteConnection, user_key: &str, counter: &str, val: i64) {
    let _ = sqlx::query(
        "INSERT INTO stats (user, counter, value) VALUES (?, ?, ?) \
         ON CONFLICT(user, counter) DO UPDATE SET value = MAX(value, excluded.value)",
    )
    .bind(user_key)
    .bind(counter)
    .bind(val)
    .execute(tx)
    .await;
}

async fn add_stat_tx(tx: &mut sqlx::SqliteConnection, user_key: &str, counter: &str, delta: i64) {
    let _ = sqlx::query(
        "INSERT INTO stats (user, counter, value) VALUES (?, ?, ?) \
         ON CONFLICT(user, counter) DO UPDATE SET value = value + excluded.value",
    )
    .bind(user_key)
    .bind(counter)
    .bind(delta)
    .execute(tx)
    .await;
}

async fn add_stat(pool: &SqlitePool, user_key: &str, counter: &str, delta: i64) {
    let _ = sqlx::query(
        "INSERT INTO stats (user, counter, value) VALUES (?, ?, ?) \
         ON CONFLICT(user, counter) DO UPDATE SET value = value + excluded.value",
    )
    .bind(user_key)
    .bind(counter)
    .bind(delta)
    .execute(pool)
    .await;
}

fn jumpstart_pack_to_option(name: &str, deck: &Value) -> OfferOption {
    let mut cards = Vec::new();
    let mut color = String::new();
    if let Some(arr) = deck.get("cards").and_then(Value::as_array) {
        for c in arr {
            let cname = c.get("cardName").and_then(Value::as_str).unwrap_or("");
            if cname.is_empty() {
                continue;
            }
            if color.is_empty() {
                match cname {
                    "Plains" => color.push('W'),
                    "Island" => color.push('U'),
                    "Swamp" => color.push('B'),
                    "Mountain" => color.push('R'),
                    "Forest" => color.push('G'),
                    _ => {}
                }
            }
            cards.push(RunCard {
                name: cname.to_string(),
                set_code: c.get("setCode").and_then(Value::as_str).map(str::to_string),
                card_number: c.get("cardNumber").and_then(Value::as_str).map(str::to_string),
                amount: c.get("amount").and_then(Value::as_i64).unwrap_or(1),
            });
        }
    }
    OfferOption {
        id: name.to_string(),
        name: name.to_string(),
        color: if color.is_empty() { None } else { Some(color) },
        cards,
        price: None,
        kind: Some("pack".into()),
        text: None,
    }
}

fn strip_pack_suffix(name: &str) -> String {
    if let Some(pos) = name.rfind(" (") {
        if name.ends_with(')') && name[pos + 2..name.len() - 1].bytes().all(|b| b.is_ascii_digit()) {
            return name[..pos].to_string();
        }
    }
    name.to_string()
}

fn bundle_offer(cd: &CareerData, data: &RunData, node_id: &str, why: &str) -> Offer {
    let g = &cd.gauntlet;
    let base_count = rules_bundles(g);
    let count = if has_run_rule(g, data, "fewerBundles") { base_count.saturating_sub(1).max(1) } else { base_count };
    let bundle_size = rules_bundle_size(g);
    let mut rng = seeded_rng(data.seed, &format!("{why}:{node_id}"));

    let mut pool: Vec<(String, Value)> = if data.colors.is_empty() {
        cd.jumpstart_packs.clone()
    } else {
        let filtered: Vec<_> = cd
            .jumpstart_packs
            .iter()
            .filter(|(name, deck)| {
                let opt = jumpstart_pack_to_option(name, deck);
                opt.color.as_deref().is_some_and(|c| c.chars().any(|ch| data.colors.contains(ch)))
            })
            .cloned()
            .collect();
        if filtered.is_empty() {
            cd.jumpstart_packs.clone()
        } else {
            filtered
        }
    };
    shuffle(&mut pool, &mut rng);

    let mut options = Vec::new();
    for (idx, (pname, pdeck)) in pool.into_iter().take(count).enumerate() {
        let opt = jumpstart_pack_to_option(&pname, &pdeck);
        let mut spells: Vec<RunCard> = Vec::new();
        for c in &opt.cards {
            if !is_basic(&c.name) {
                for _ in 0..c.amount.max(1) {
                    let mut one = c.clone();
                    one.amount = 1;
                    spells.push(one);
                }
            }
        }
        shuffle(&mut spells, &mut rng);
        let mut merged: Vec<RunCard> = Vec::new();
        let mut index_map: HashMap<String, usize> = HashMap::new();
        for c in spells.into_iter().take(bundle_size) {
            let k = format!(
                "{}|{}|{}",
                c.set_code.as_deref().unwrap_or(""),
                c.card_number.as_deref().unwrap_or(""),
                c.name
            );
            if let Some(&pos) = index_map.get(&k) {
                merged[pos].amount += 1;
            } else {
                index_map.insert(k, merged.len());
                merged.push(c);
            }
        }
        options.push(OfferOption {
            id: format!("{pname}#{idx}"),
            name: format!("{} bundle", strip_pack_suffix(&pname)),
            color: opt.color,
            cards: merged,
            price: None,
            kind: Some("bundle".into()),
            text: None,
        });
    }
    Offer { kind: "bundle".into(), pick: 1, options, node: Some(node_id.to_string()), ..Default::default() }
}

fn relic_option_val(r: &Value) -> OfferOption {
    OfferOption {
        id: r.get("id").and_then(Value::as_str).unwrap_or("relic").to_string(),
        name: r.get("name").and_then(Value::as_str).unwrap_or("Relic").to_string(),
        color: None,
        cards: Vec::new(),
        price: None,
        kind: Some("relic".into()),
        text: r.get("text").and_then(Value::as_str).map(str::to_string),
    }
}

fn relics_left<'a>(g: &'a Value, data: &RunData) -> Vec<&'a Value> {
    g.get("relics")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter(|r| {
                    r.get("id").and_then(Value::as_str).is_some_and(|id| !data.relics.iter().any(|owned| owned == id))
                })
                .collect()
        })
        .unwrap_or_default()
}

fn relic_offer(g: &Value, data: &RunData, node_id: &str) -> Option<Offer> {
    let mut left = relics_left(g, data);
    if left.is_empty() {
        return None;
    }
    let mut rng = seeded_rng(data.seed, &format!("relic:{node_id}:{}", data.relics.len()));
    shuffle(&mut left, &mut rng);
    let options = left.into_iter().take(3).map(relic_option_val).collect();
    Some(Offer {
        kind: "relic".into(),
        pick: 1,
        options,
        title: Some("Pick a relic".into()),
        node: Some(node_id.to_string()),
        ..Default::default()
    })
}

fn shop_offer(cd: &CareerData, data: &RunData, node_id: &str) -> Offer {
    let g = &cd.gauntlet;
    let mut offer = bundle_offer(cd, data, node_id, "shop");
    offer.kind = "shop".into();
    offer.title = Some("Shop".into());
    offer.text = Some("Spend run coins on bundles, a relic or healing, then leave when you're done.".into());
    let bprice = shop_price(g, data, rules_map_i64(g, "bundlePrice", 25));
    for opt in &mut offer.options {
        opt.price = Some(bprice);
    }
    let mut left = relics_left(g, data);
    if !left.is_empty() {
        let mut rng = seeded_rng(data.seed, &format!("shop-relic:{node_id}"));
        let idx = rng.gen_range(left.len());
        let mut ro = relic_option_val(left.swap_remove(idx));
        ro.id = format!("relic:{}", ro.id);
        ro.price = Some(shop_price(g, data, rules_map_i64(g, "relicPrice", 40)));
        offer.options.push(ro);
    }
    if data.wounds > 0 {
        let wlife = wound_life(g, data);
        offer.options.push(OfferOption {
            id: "heal".into(),
            name: "Heal a wound".into(),
            color: None,
            cards: Vec::new(),
            price: Some(shop_price(g, data, rules_map_i64(g, "healPrice", 15))),
            kind: Some("heal".into()),
            text: Some(format!("Each wound costs {wlife} life at the start of a fight.")),
        });
    }
    offer.options.push(OfferOption {
        id: "leave".into(),
        name: "Leave the shop".into(),
        color: None,
        cards: Vec::new(),
        price: None,
        kind: Some("leave".into()),
        text: None,
    });
    offer
}

fn rest_offer(g: &Value, data: &RunData, node_id: &str) -> Offer {
    let wlife = wound_life(g, data);
    let count = if has_run_rule(g, data, "fewerBundles") {
        rules_bundles(g).saturating_sub(1).max(1)
    } else {
        rules_bundles(g)
    };
    let bsize = rules_bundle_size(g);
    let mut options = vec![
        OfferOption {
            id: "heal".into(),
            name: if data.wounds > 0 { "Heal every wound".into() } else { "Rest".into() },
            kind: Some("heal".into()),
            text: Some(if data.wounds > 0 {
                format!(
                    "Your {} {} {} life at the start of each fight; this heals them all.",
                    if data.wounds == 1 { "wound".to_string() } else { format!("{} wounds", data.wounds) },
                    if data.wounds == 1 { "costs" } else { "cost" },
                    data.wounds * wlife
                )
            } else {
                "Nothing to heal: resting changes nothing.".into()
            }),
            ..Default::default()
        },
        OfferOption {
            id: "train".into(),
            name: "Train: pick a bundle".into(),
            kind: Some("train".into()),
            text: Some(format!("Pick one of {count} bundles of {bsize} cards for your deck.")),
            ..Default::default()
        },
    ];
    if data.deck.iter().any(|c| !is_basic(&c.name)) {
        options.push(OfferOption {
            id: "trim".into(),
            name: "Trim: cut a card".into(),
            kind: Some("trim".into()),
            text: Some("Remove one non-basic card from your run deck to tighten your draws.".into()),
            ..Default::default()
        });
    }
    Offer {
        kind: "rest".into(),
        pick: 1,
        options,
        title: Some("A place to rest".into()),
        text: Some(if data.wounds > 0 {
            "Heal your wounds, or train with a new bundle.".into()
        } else {
            "No wounds to heal: train with a new bundle, or just rest.".into()
        }),
        node: Some(node_id.to_string()),
        ..Default::default()
    }
}

fn card_key(c: &RunCard) -> String {
    format!("{}|{}|{}", c.set_code.as_deref().unwrap_or(""), c.card_number.as_deref().unwrap_or(""), c.name)
}

fn trim_offer(data: &RunData, node_id: &str) -> Offer {
    let mut nonbasics: Vec<RunCard> = data.deck.iter().filter(|c| !is_basic(&c.name)).cloned().collect();
    nonbasics.sort_by(|a, b| a.name.cmp(&b.name));
    let mut options: Vec<OfferOption> = nonbasics
        .into_iter()
        .map(|c| OfferOption {
            id: card_key(&c),
            name: if c.amount > 1 { format!("{} (x{})", c.name, c.amount) } else { c.name.clone() },
            kind: Some("trim".into()),
            cards: vec![c],
            ..Default::default()
        })
        .collect();
    options.push(OfferOption {
        id: "skip".into(),
        name: "Keep every card".into(),
        kind: Some("leave".into()),
        ..Default::default()
    });
    Offer {
        kind: "trim".into(),
        pick: 1,
        options,
        title: Some("Trim your deck".into()),
        text: Some("Cut one copy of a non-basic card from your run deck to tighten your draws.".into()),
        node: Some(node_id.to_string()),
        ..Default::default()
    }
}

fn event_offer(g: &Value, data: &RunData, node_id: &str) -> Offer {
    let events = g.get("events").and_then(Value::as_array).cloned().unwrap_or_default();
    if events.is_empty() {
        return rest_offer(g, data, node_id);
    }
    let mut rng = seeded_rng(data.seed, &format!("event:{node_id}"));
    let ev = &events[rng.gen_range(events.len())];
    let wlife = wound_life(g, data);
    let left_any = !relics_left(g, data).is_empty();
    let count = if has_run_rule(g, data, "fewerBundles") {
        rules_bundles(g).saturating_sub(1).max(1)
    } else {
        rules_bundles(g)
    };
    let bsize = rules_bundle_size(g);
    let options = ev
        .get("options")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .map(|c| {
                    let coins = c.get("coins").and_then(Value::as_i64).unwrap_or(0);
                    let wound = c.get("wound").and_then(Value::as_i64).unwrap_or(0);
                    let heal = c.get("heal").and_then(Value::as_i64).unwrap_or(0);
                    let gamble = c.get("gamble").and_then(Value::as_bool).unwrap_or(false);
                    let relic = c.get("relic").and_then(Value::as_bool).unwrap_or(false);
                    let upgrade = c.get("upgrade").and_then(Value::as_bool).unwrap_or(false);
                    let trim = c.get("trim").and_then(Value::as_bool).unwrap_or(false);
                    let bundle = c.get("bundle").and_then(Value::as_bool).unwrap_or(false);
                    let mut parts = Vec::new();
                    if coins < 0 {
                        parts.push(format!("Costs {} run coins.", -coins));
                    } else if coins > 0 {
                        parts.push(format!("Gain {coins} run coins."));
                    }
                    if wound > 0 {
                        parts.push(format!(
                            "{}: you start each fight {} life down until you heal.",
                            if wound == 1 { "Take a wound".to_string() } else { format!("Take {wound} wounds") },
                            wound * wlife
                        ));
                    }
                    if heal > 0 {
                        if data.wounds <= 0 {
                            parts.push("You have no wounds, so there is nothing to heal.".into());
                        } else if heal >= data.wounds {
                            parts.push(if data.wounds == 1 {
                                "Heals your wound.".into()
                            } else {
                                format!("Heals all {} of your wounds.", data.wounds)
                            });
                        } else {
                            parts.push(format!("Heals {heal} of your {} wounds.", data.wounds));
                        }
                    }
                    if gamble {
                        parts.push(format!(
                            "Even odds: 30 run coins, or a wound ({wlife} life less each fight until you heal)."
                        ));
                    }
                    if relic {
                        parts.push(
                            if left_any {
                                "Then pick one of up to three relics: edges that last the whole run."
                            } else {
                                "You already have every relic, so there's none to gain."
                            }
                            .into(),
                        );
                    } else if upgrade {
                        parts.push(
                            "Then pick one of three rare or mythic cards in your colors to forge into your deck."
                                .into(),
                        );
                    } else if trim {
                        parts.push("Cut one non-basic card from your run deck to tighten your draws.".into());
                    } else if bundle {
                        parts.push(format!("Then pick one of {count} bundles of {bsize} cards for your deck."));
                    }
                    if parts.is_empty() {
                        parts.push("Nothing happens; you move on.".into());
                    }
                    OfferOption {
                        id: c.get("id").and_then(Value::as_str).unwrap_or("opt").to_string(),
                        name: c.get("label").and_then(Value::as_str).unwrap_or("Continue").to_string(),
                        kind: Some("choice".into()),
                        price: if coins < 0 { Some(-coins) } else { None },
                        text: Some(parts.join(" ")),
                        ..Default::default()
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    Offer {
        kind: "event".into(),
        pick: 1,
        options,
        title: ev.get("name").and_then(Value::as_str).map(str::to_string),
        text: ev.get("text").and_then(Value::as_str).map(str::to_string),
        node: Some(node_id.to_string()),
        event: ev.get("id").and_then(Value::as_str).map(str::to_string),
        ..Default::default()
    }
}

fn add_cards_to_deck(data: &mut RunData, opt: &OfferOption) {
    let mut index: HashMap<String, usize> = HashMap::new();
    for (i, c) in data.deck.iter().enumerate() {
        index.insert(card_key(c), i);
    }
    for c in &opt.cards {
        let k = card_key(c);
        if let Some(&pos) = index.get(&k) {
            data.deck[pos].amount += c.amount.max(1);
        } else {
            let mut copy = c.clone();
            copy.amount = copy.amount.max(1);
            index.insert(k, data.deck.len());
            data.deck.push(copy);
        }
    }
    if let Some(color) = &opt.color {
        for ch in color.chars() {
            if !data.colors.contains(ch) {
                data.colors.push(ch);
            }
        }
    }
}

fn resolve_offer(data: &mut RunData) {
    data.offer = None;
    if let Some(at) = data.at.clone() {
        if let Some(node) = find_node(data, Some(&at)) {
            if !is_fight(&node.node_type) && !data.cleared.contains(&at) {
                data.cleared.push(at);
            }
        }
    }
}

const DRAFT_SEATS: usize = 8;
const DRAFT_PACKS: i64 = 3;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct GauntletDraftState {
    round: i64,
    pick: i64,
    packs: Vec<Vec<LimitedCard>>,
    pools: Vec<Vec<LimitedCard>>,
}

fn draft_offer(state: &GauntletDraftState) -> Offer {
    let pack = state.packs.first().map(Vec::as_slice).unwrap_or(&[]);
    let options: Vec<OfferOption> = pack
        .iter()
        .enumerate()
        .map(|(i, c)| OfferOption {
            id: i.to_string(),
            name: c.name.clone(),
            color: None,
            cards: vec![RunCard {
                name: c.name.clone(),
                set_code: Some(c.set_code.clone()),
                card_number: Some(c.card_number.clone()),
                amount: 1,
            }],
            price: None,
            kind: Some("card".into()),
            text: None,
        })
        .collect();
    Offer {
        kind: "draft".into(),
        pick: 1,
        options,
        title: Some("Draft".into()),
        text: Some(
            "Pick a card; seven bots pick theirs and the packs pass. Three packs, then the coach builds your deck."
                .into(),
        ),
        round: Some(state.round),
        draft_pick: Some(state.pick),
        ..Default::default()
    }
}

fn collapse_run_cards(cards: &[LimitedCard]) -> Vec<RunCard> {
    let mut by_key: HashMap<String, RunCard> = HashMap::new();
    let mut order: Vec<String> = Vec::new();
    for c in cards {
        let key = format!("{}|{}|{}", c.set_code, c.card_number, c.name);
        if let Some(existing) = by_key.get_mut(&key) {
            existing.amount += 1;
        } else {
            order.push(key.clone());
            by_key.insert(
                key,
                RunCard {
                    name: c.name.clone(),
                    set_code: if c.set_code.is_empty() { None } else { Some(c.set_code.clone()) },
                    card_number: if c.card_number.is_empty() { None } else { Some(c.card_number.clone()) },
                    amount: 1,
                },
            );
        }
    }
    order.into_iter().filter_map(|k| by_key.remove(&k)).collect()
}

fn built_draft_offer(pool: &[LimitedCard], set_code: &str, seed: u64) -> Offer {
    let mut rng = seeded_rng(seed, "draft-build");
    let ranked = rank_color_pairs(pool);
    let mut options = Vec::new();
    for (pair, label, score) in ranked.into_iter().take(2) {
        let built = build_pair_limited_deck(pool, pair, set_code, &mut rng);
        let cards = collapse_run_cards(&built.main);
        let spells = built.main.iter().filter(|c| !c.is_land).count();
        let lands = built.main.len().saturating_sub(spells);
        let reason = format!("{spells} spells, {lands} lands (score {score:.1}).");
        options.push(OfferOption {
            id: label.clone(),
            name: format!("{label} ({spells} spells / {lands} lands)"),
            color: Some(label),
            cards,
            price: None,
            kind: Some("pack".into()),
            text: Some(reason),
        });
    }
    Offer {
        kind: "start".into(),
        pick: 1,
        options,
        title: Some("Your draft, built".into()),
        text: Some("The coach built the two best color pairs of your picks. Take one to the map.".into()),
        ..Default::default()
    }
}

async fn make_start_offer(cd: &CareerData, data: &mut RunData, catalog: Option<&Catalog>) -> Result<Offer, String> {
    let g = &cd.gauntlet;
    let variant = data.variant.as_deref().unwrap_or("jumpstart");
    let start_packs = rules_start_packs(g);
    let pick_start = rules_pick_start(g);

    if variant == "commander" {
        let mut pool = g.get("commanders").and_then(Value::as_array).cloned().unwrap_or_default();
        if pool.is_empty() {
            return Err("No commanders are configured for Commanders of the Spire.".into());
        }
        let mut rng = seeded_rng(data.seed, "commander");
        shuffle(&mut pool, &mut rng);
        let mut options = Vec::new();
        for c in pool.into_iter().take(3) {
            let cname = c.get("name").and_then(Value::as_str).unwrap_or("Krenko, Mob Boss");
            let cid = c.get("id").and_then(Value::as_str).unwrap_or("krenko");
            let colors = c.get("colors").and_then(Value::as_str).unwrap_or("R");
            let relic_id = c.get("relic").and_then(Value::as_str);
            let mut text = c.get("text").and_then(Value::as_str).unwrap_or("").to_string();
            if let Some(rid) = relic_id {
                if let Some(r) = relic_by_id(g, rid) {
                    let rn = r.get("name").and_then(Value::as_str).unwrap_or(rid);
                    let rt = r.get("text").and_then(Value::as_str).unwrap_or("");
                    text = format!("{text} Starts with {rn}: {rt}");
                }
            }
            let cover = match catalog {
                Some(cat) => cat.lookup_card_cover(cname).await,
                None => None,
            };
            let card = RunCard {
                name: cname.to_string(),
                set_code: cover.as_ref().and_then(|v| v.get("setCode").and_then(Value::as_str)).map(str::to_string),
                card_number: cover
                    .as_ref()
                    .and_then(|v| v.get("cardNumber").and_then(Value::as_str))
                    .map(str::to_string),
                amount: 1,
            };
            options.push(OfferOption {
                id: cid.to_string(),
                name: cname.to_string(),
                color: Some(colors.to_string()),
                cards: vec![card],
                price: None,
                kind: Some("commander".into()),
                text: Some(text),
            });
        }
        return Ok(Offer {
            kind: "commander".into(),
            pick: 1,
            options,
            title: Some("Choose your Commander".into()),
            text: Some(
                "Draft 1 of 3 Legendary Commanders. Each comes with a signature starting Command Relic, followed by two color-matched singleton packs."
                    .into(),
            ),
            ..Default::default()
        });
    }

    if variant == "pauper" || variant == "singleton" {
        if let Some(cat) = catalog {
            let common_only = variant == "pauper";
            let mut colors = ['W', 'U', 'B', 'R', 'G'];
            let mut rng = seeded_rng(data.seed, "start");
            shuffle(&mut colors, &mut rng);
            let mut options = Vec::new();
            for ch in colors {
                if options.len() >= start_packs {
                    break;
                }
                let mut spells = cat.mono_color_spells(&["JMP", "M21"], common_only, false, ch).await;
                if spells.is_empty() {
                    continue;
                }
                shuffle(&mut spells, &mut rng);
                let label = if common_only { "commons" } else { "singles" };
                let pname = format!("{} {} ({})", color_name(ch), label, 1 + rng.gen_range(99));
                let mut cards: Vec<RunCard> = spells
                    .into_iter()
                    .take(13)
                    .map(|c| RunCard {
                        name: c.name,
                        set_code: Some(c.set_code),
                        card_number: Some(c.card_number),
                        amount: 1,
                    })
                    .collect();
                cards.push(RunCard {
                    name: basic_for_color(ch).to_string(),
                    set_code: None,
                    card_number: None,
                    amount: 7,
                });
                options.push(OfferOption {
                    id: pname.clone(),
                    name: pname,
                    color: Some(ch.to_string()),
                    cards,
                    price: None,
                    kind: Some("pack".into()),
                    text: None,
                });
            }
            if options.len() >= 2 {
                return Ok(Offer {
                    kind: "start".into(),
                    pick: pick_start.min(options.len()),
                    options,
                    ..Default::default()
                });
            }
        }
    }

    if variant == "draft" {
        if let Some(cat) = catalog {
            let set_code = data.set_code.as_deref().unwrap_or("FDN");
            if let Ok((info, pool)) = cat.booster_pool(set_code).await {
                let mut rng = seeded_rng(data.seed, "draft-pack-1");
                let mut packs = Vec::with_capacity(DRAFT_SEATS);
                for _ in 0..DRAFT_SEATS {
                    let b = generate_booster(&info, &pool, &mut rng);
                    if !b.is_empty() {
                        packs.push(b);
                    }
                }
                if packs.len() == DRAFT_SEATS {
                    let state = GauntletDraftState { round: 1, pick: 1, packs, pools: vec![Vec::new(); DRAFT_SEATS] };
                    let offer = draft_offer(&state);
                    data.draft = serde_json::to_value(&state).ok();
                    return Ok(offer);
                }
            }
        }
    }

    // Jumpstart (default, or fallback when catalog is absent in unit tests)
    let mut packs = cd.jumpstart_packs.clone();
    if packs.is_empty() {
        return Err("No starting packs are available.".into());
    }
    let mut rng = seeded_rng(data.seed, "start");
    shuffle(&mut packs, &mut rng);
    let options: Vec<OfferOption> =
        packs.into_iter().take(start_packs).map(|(name, deck)| jumpstart_pack_to_option(&name, &deck)).collect();
    Ok(Offer { kind: "start".into(), pick: pick_start.min(options.len()), options, ..Default::default() })
}

async fn commander_pack_offer(cd: &CareerData, data: &RunData, catalog: Option<&Catalog>) -> Offer {
    let mut options = Vec::new();
    let palette = if data.colors.is_empty() { "WUBRG".to_string() } else { data.colors.clone() };
    let chars: Vec<char> = palette.chars().collect();
    let mut rng = seeded_rng(data.seed, "commander-packs");

    if let Some(cat) = catalog {
        for i in 0..4 {
            let ch = chars[i % chars.len()];
            let mut spells = cat.mono_color_spells(&["JMP", "M21"], false, false, ch).await;
            if spells.is_empty() {
                continue;
            }
            shuffle(&mut spells, &mut rng);
            let pname = format!("{} command pack ({})", color_name(ch), i + 1);
            let mut cards: Vec<RunCard> = spells
                .into_iter()
                .take(13)
                .map(|c| RunCard {
                    name: c.name,
                    set_code: Some(c.set_code),
                    card_number: Some(c.card_number),
                    amount: 1,
                })
                .collect();
            cards.push(RunCard { name: basic_for_color(ch).to_string(), set_code: None, card_number: None, amount: 7 });
            options.push(OfferOption {
                id: pname.clone(),
                name: pname,
                color: Some(ch.to_string()),
                cards,
                price: None,
                kind: Some("pack".into()),
                text: None,
            });
        }
    }
    if options.len() < 2 {
        let mut packs = cd.jumpstart_packs.clone();
        shuffle(&mut packs, &mut rng);
        options = packs.into_iter().take(4).map(|(n, d)| jumpstart_pack_to_option(&n, &d)).collect();
    }
    Offer {
        kind: "start".into(),
        pick: rules_pick_start(&cd.gauntlet).min(options.len()),
        options,
        title: Some("Pick two command packs".into()),
        text: Some(format!(
            "Build your roguelike Commander deck around {}.",
            data.commander.as_ref().map(|c| c.name.as_str()).unwrap_or("your commander")
        )),
        ..Default::default()
    }
}

async fn pay_reward_tier_tx(tx: &mut sqlx::SqliteConnection, user_key: &str, g: &Value, wins: i64) {
    let Some(rewards) = g.get("rewards").and_then(Value::as_array) else { return };
    let mut best: Option<&Value> = None;
    for r in rewards {
        let rw = r.get("wins").and_then(Value::as_i64).unwrap_or(0);
        if rw <= wins && best.is_none_or(|b| rw > b.get("wins").and_then(Value::as_i64).unwrap_or(0)) {
            best = Some(r);
        }
    }
    let Some(payout) = best else { return };
    let coins = payout.get("coins").and_then(Value::as_i64).unwrap_or(0);
    let packs = payout.get("packs").and_then(Value::as_i64).unwrap_or(0);
    let wildcard = payout.get("wildcard").and_then(Value::as_str);
    if coins > 0 || packs > 0 {
        let _ = sqlx::query("UPDATE profile SET coins = coins + ?, pack_tokens = pack_tokens + ? WHERE user = ?")
            .bind(coins)
            .bind(packs)
            .bind(user_key)
            .execute(&mut *tx)
            .await;
    }
    if let Some(wc) = wildcard {
        let col = match wc {
            "common" => Some("wc_common"),
            "uncommon" => Some("wc_uncommon"),
            "rare" => Some("wc_rare"),
            "mythic" => Some("wc_mythic"),
            _ => None,
        };
        if let Some(col) = col {
            let q = format!("UPDATE profile SET {col} = {col} + 1 WHERE user = ?");
            let _ = sqlx::query(&q).bind(user_key).execute(&mut *tx).await;
        }
    }
}

// ---- Public RPC operations ----

pub async fn state(pool: &SqlitePool, cd: &CareerData, user_key: &str) -> Value {
    let g = &cd.gauntlet;
    let rows = sqlx::query(
        "SELECT id, started, ended, state, wins, losses, data FROM runs \
         WHERE user = ? AND kind = ? ORDER BY started DESC LIMIT 10",
    )
    .bind(user_key)
    .bind(KIND)
    .fetch_all(pool)
    .await
    .unwrap_or_default();

    let mut active_run: Option<Value> = None;
    let mut recent: Vec<Value> = Vec::new();
    let mut best_wins: i64 = 0;

    for db_row in &rows {
        let Some(row) = load_row_from_db(db_row) else { continue };
        let view = run_view(cd, &row);
        if row.state == "active" {
            if active_run.is_none() {
                active_run = Some(view);
            }
        } else {
            best_wins = best_wins.max(row.wins);
            recent.push(view);
        }
    }

    let open = ascension_open(pool, user_key).await;
    let rewards = g.get("rewards").cloned().unwrap_or_else(|| json!([]));
    let ascension = g.get("ascension").cloned().unwrap_or_else(|| json!([]));
    let modes = g.get("modes").filter(|v| v.is_array()).cloned().unwrap_or_else(default_modes);
    let variants = g.get("variants").filter(|v| v.is_array()).cloned().unwrap_or_else(default_variants);
    let relics = g.get("relics").cloned().unwrap_or_else(|| json!([]));

    let mut out = json!({
        "entryCoins": rules_entry_coins(g),
        "maxWins": rules_max_wins(g),
        "rewards": rewards,
        "bestWins": best_wins,
        "recent": recent,
        "ascensionOpen": open,
        "ascension": ascension,
        "modes": modes,
        "variants": variants,
        "relics": relics,
    });
    if let Some(run) = active_run {
        out["run"] = run;
    }
    out
}

pub async fn start(
    pool: &SqlitePool,
    cd: &CareerData,
    catalog: Option<&Catalog>,
    user_key: &str,
    options: Option<&Value>,
    now: i64,
) -> Result<Value, String> {
    let g = &cd.gauntlet;
    let opts = options.and_then(Value::as_object);
    let mode = opts.and_then(|o| o.get("mode")).and_then(Value::as_str).unwrap_or(MODE_MAP);
    if mode != MODE_MAP && mode != MODE_BOSS_RUSH && mode != MODE_ENDLESS {
        return Err("A run is the map, a boss rush or endless.".into());
    }
    let variant = opts.and_then(|o| o.get("variant")).and_then(Value::as_str).unwrap_or("jumpstart");
    if !matches!(variant, "jumpstart" | "pauper" | "singleton" | "cube" | "draft" | "commander") {
        return Err(format!("There's no {variant} gauntlet."));
    }
    let req_asc = opts.and_then(|o| o.get("ascension")).and_then(Value::as_i64).unwrap_or(0);
    let plane_chase = opts.and_then(|o| o.get("planeChase")).and_then(Value::as_bool).unwrap_or(false);
    let cube_id = opts.and_then(|o| o.get("cubeId")).and_then(Value::as_str).map(str::to_string);
    let cube_cards = opts
        .and_then(|o| o.get("cubeCards"))
        .and_then(Value::as_array)
        .map(|arr| arr.iter().filter_map(Value::as_str).map(str::to_string).collect::<Vec<_>>());
    let set_code = opts.and_then(|o| o.get("setCode")).and_then(Value::as_str).map(str::to_string);

    let seed = if let Some(raw_seed) =
        opts.and_then(|o| o.get("seed")).and_then(Value::as_str).filter(|s| !s.trim().is_empty())
    {
        parse_seed(raw_seed).ok_or_else(|| "That isn't a run seed. A seed looks like K7Q2-9F3M.".to_string())?
    } else {
        (uuid::Uuid::new_v4().as_u128() as u64) & 0xFFFFFFFFFF
    };

    let existing: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM runs WHERE user = ? AND kind = ? AND state = 'active'")
            .bind(user_key)
            .bind(KIND)
            .fetch_one(pool)
            .await
            .unwrap_or(0);
    if existing > 0 {
        return Err("Finish or give up your gauntlet run first.".into());
    }

    let open = ascension_open(pool, user_key).await;
    if req_asc < 0 || req_asc > open {
        return Err(if open == 0 {
            "Beat the last boss of the map to open ascension.".into()
        } else {
            format!("Ascension {open} is the highest open to you.")
        });
    }
    if req_asc > 0 && mode != MODE_MAP {
        return Err("Ascension is for the map.".into());
    }

    let entry_coins = rules_entry_coins(g);
    let coins: i64 = sqlx::query_scalar("SELECT coins FROM profile WHERE user = ?")
        .bind(user_key)
        .fetch_optional(pool)
        .await
        .ok()
        .flatten()
        .unwrap_or(0);
    if coins < entry_coins {
        return Err(format!("A gauntlet run costs {entry_coins} coins; you have {coins}."));
    }

    let bosses_len = g.get("bosses").and_then(Value::as_array).map(Vec::len).unwrap_or(8);
    let mut data = RunData {
        colors: String::new(),
        commander: None,
        deck: Vec::new(),
        offer: None,
        mode: Some(mode.to_string()),
        variant: Some(variant.to_string()),
        plane_chase,
        seed,
        ascension: req_asc,
        run_coins: 0,
        wounds: 0,
        relics: Vec::new(),
        map: if mode == MODE_MAP {
            let mut rng = seeded_rng(seed, "map");
            Some(generate_map(g, bosses_len, &mut rng))
        } else {
            None
        },
        at: None,
        cleared: Vec::new(),
        cube_id,
        cube_cards,
        set_code,
        draft: None,
    };
    data.offer = Some(make_start_offer(cd, &mut data, catalog).await?);

    let updated = sqlx::query("UPDATE profile SET coins = coins - ? WHERE user = ? AND coins >= ?")
        .bind(entry_coins)
        .bind(user_key)
        .bind(entry_coins)
        .execute(pool)
        .await
        .map_err(|e| e.to_string())?;
    if updated.rows_affected() == 0 {
        return Err(format!("A gauntlet run costs {entry_coins} coins; you have {coins}."));
    }

    let row = RunRow {
        id: uuid::Uuid::new_v4().to_string(),
        started: now,
        ended: None,
        state: "active".into(),
        wins: 0,
        losses: 0,
        data,
    };
    save_row(pool, user_key, &row).await?;
    add_stat(pool, user_key, "gauntlet_runs", 1).await;
    Ok(run_view(cd, &row))
}

pub async fn move_to(pool: &SqlitePool, cd: &CareerData, user_key: &str, node_id: &str) -> Result<Value, String> {
    let mut row = active_run_row(pool, user_key).await?;
    if mode_of(&row.data) != MODE_MAP {
        return Err("This run has no map.".into());
    }
    if row.data.offer.is_some() {
        return Err("Make your pick first.".into());
    }
    if !open_choices(&row.data).iter().any(|c| c == node_id) {
        return Err("You can't go there from here.".into());
    }
    let node_type = find_node(&row.data, Some(node_id))
        .map(|n| n.node_type.clone())
        .ok_or_else(|| "Unknown map node.".to_string())?;
    row.data.at = Some(node_id.to_string());
    match node_type.as_str() {
        SHOP => row.data.offer = Some(shop_offer(cd, &row.data, node_id)),
        REST => row.data.offer = Some(rest_offer(&cd.gauntlet, &row.data, node_id)),
        EVENT => row.data.offer = Some(event_offer(&cd.gauntlet, &row.data, node_id)),
        _ => {}
    }
    save_row(pool, user_key, &row).await?;
    Ok(run_view(cd, &row))
}

pub async fn pick(
    pool: &SqlitePool,
    cd: &CareerData,
    catalog: Option<&Catalog>,
    user_key: &str,
    option_ids: &[String],
) -> Result<Value, String> {
    let mut row = active_run_row(pool, user_key).await?;
    let offer = row.data.offer.clone().ok_or_else(|| "There's nothing to pick right now.".to_string())?;
    let unique: HashSet<&String> = option_ids.iter().collect();
    if option_ids.len() != offer.pick || unique.len() != option_ids.len() {
        return Err(format!("Pick {} {}.", offer.pick, if offer.pick == 1 { "option" } else { "options" }));
    }
    let mut chosen = Vec::with_capacity(option_ids.len());
    for id in option_ids {
        let opt = offer
            .options
            .iter()
            .find(|c| &c.id == id)
            .cloned()
            .ok_or_else(|| "That isn't one of the options.".to_string())?;
        chosen.push(opt);
    }

    let g = &cd.gauntlet;
    match offer.kind.as_str() {
        "draft" => {
            let idx: usize = chosen[0].id.parse().map_err(|_| "That card isn't in the pack.".to_string())?;
            let draft_val = row.data.draft.take().ok_or_else(|| "This draft is no longer active.".to_string())?;
            let mut draft: GauntletDraftState =
                serde_json::from_value(draft_val).map_err(|_| "This draft state could not be read.".to_string())?;
            if draft.packs.is_empty() || idx >= draft.packs[0].len() {
                return Err("That card isn't in the pack.".into());
            }
            if draft.pools.len() < draft.packs.len() {
                draft.pools.resize_with(draft.packs.len(), Vec::new);
            }
            let picked = draft.packs[0].remove(idx);
            draft.pools[0].push(picked);
            for seat in 1..draft.packs.len() {
                if !draft.packs[seat].is_empty() {
                    let bot_idx = bot_pick_index(&draft.packs[seat], &draft.pools[seat]);
                    let bot_card = draft.packs[seat].remove(bot_idx);
                    draft.pools[seat].push(bot_card);
                }
            }
            if draft.round % 2 == 1 {
                draft.packs.rotate_right(1);
            } else {
                draft.packs.rotate_left(1);
            }
            draft.pick += 1;
            if draft.packs[0].is_empty() {
                let set_code = row.data.set_code.as_deref().unwrap_or("FDN").to_string();
                if draft.round < DRAFT_PACKS {
                    draft.round += 1;
                    draft.pick = 1;
                    if let Some(cat) = catalog {
                        if let Ok((info, pool)) = cat.booster_pool(&set_code).await {
                            let mut rng = seeded_rng(row.data.seed, &format!("draft-pack-{}", draft.round));
                            draft.packs = (0..DRAFT_SEATS).map(|_| generate_booster(&info, &pool, &mut rng)).collect();
                            row.data.offer = Some(draft_offer(&draft));
                            row.data.draft = serde_json::to_value(&draft).ok();
                        } else {
                            let player_pool = draft.pools.into_iter().next().unwrap_or_default();
                            row.data.offer = Some(built_draft_offer(&player_pool, &set_code, row.data.seed));
                        }
                    } else {
                        let player_pool = draft.pools.into_iter().next().unwrap_or_default();
                        row.data.offer = Some(built_draft_offer(&player_pool, &set_code, row.data.seed));
                    }
                } else {
                    let player_pool = draft.pools.into_iter().next().unwrap_or_default();
                    row.data.offer = Some(built_draft_offer(&player_pool, &set_code, row.data.seed));
                }
            } else {
                row.data.offer = Some(draft_offer(&draft));
                row.data.draft = serde_json::to_value(&draft).ok();
            }
        }
        "commander" => {
            let opt = &chosen[0];
            let cmd = g
                .get("commanders")
                .and_then(Value::as_array)
                .and_then(|arr| arr.iter().find(|c| c.get("id").and_then(Value::as_str) == Some(opt.id.as_str())))
                .ok_or_else(|| "That commander isn't available.".to_string())?;
            row.data.commander = opt.cards.first().cloned();
            row.data.colors = cmd.get("colors").and_then(Value::as_str).unwrap_or("").to_string();
            if let Some(rid) = cmd.get("relic").and_then(Value::as_str) {
                if relic_by_id(g, rid).is_some() && !row.data.relics.iter().any(|r| r == rid) {
                    row.data.relics.push(rid.to_string());
                }
            }
            row.data.offer = Some(commander_pack_offer(cd, &row.data, catalog).await);
        }
        "shop" => {
            let opt = &chosen[0];
            if opt.kind.as_deref() == Some("leave") {
                resolve_offer(&mut row.data);
            } else {
                let price = opt.price.unwrap_or(0);
                if row.data.run_coins < price {
                    return Err(format!("That costs {price} run coins; you have {}.", row.data.run_coins));
                }
                row.data.run_coins -= price;
                match opt.kind.as_deref() {
                    Some("relic") => {
                        let rid = opt.id.strip_prefix("relic:").unwrap_or(&opt.id);
                        row.data.relics.push(rid.to_string());
                    }
                    Some("heal") => {
                        row.data.wounds = (row.data.wounds - 1).max(0);
                    }
                    _ => add_cards_to_deck(&mut row.data, opt),
                }
                let mut next_offer = offer;
                next_offer.options.retain(|o| o.id != opt.id);
                if opt.kind.as_deref() == Some("heal") && row.data.wounds > 0 {
                    let pos = next_offer.options.len().saturating_sub(1);
                    next_offer.options.insert(pos, opt.clone());
                }
                row.data.offer = Some(next_offer);
            }
        }
        "rest" => {
            let opt = &chosen[0];
            let node_id = offer.node.clone().unwrap_or_default();
            match opt.kind.as_deref() {
                Some("heal") => {
                    row.data.wounds = 0;
                    resolve_offer(&mut row.data);
                }
                Some("trim") => {
                    row.data.offer = Some(trim_offer(&row.data, &node_id));
                }
                _ => {
                    row.data.offer = Some(bundle_offer(cd, &row.data, &node_id, "train"));
                }
            }
        }
        "trim" => {
            let opt = &chosen[0];
            if opt.kind.as_deref() != Some("leave") {
                if let Some(pos) = row.data.deck.iter().position(|c| card_key(c) == opt.id) {
                    if row.data.deck[pos].amount > 1 {
                        row.data.deck[pos].amount -= 1;
                    } else {
                        row.data.deck.remove(pos);
                    }
                }
            }
            resolve_offer(&mut row.data);
        }
        "event" => {
            let opt = &chosen[0];
            let node_id = offer.node.clone().unwrap_or_default();
            let ev = g
                .get("events")
                .and_then(Value::as_array)
                .and_then(|arr| arr.iter().find(|e| e.get("id").and_then(Value::as_str) == offer.event.as_deref()));
            let choice = ev.and_then(|e| {
                e.get("options")
                    .and_then(Value::as_array)
                    .and_then(|arr| arr.iter().find(|c| c.get("id").and_then(Value::as_str) == Some(opt.id.as_str())))
            });
            if let Some(c) = choice {
                let coins = c.get("coins").and_then(Value::as_i64).unwrap_or(0);
                if coins < 0 && row.data.run_coins < -coins {
                    return Err(format!("That takes {} run coins; you have {}.", -coins, row.data.run_coins));
                }
                row.data.run_coins = (row.data.run_coins + coins).max(0);
                row.data.wounds += c.get("wound").and_then(Value::as_i64).unwrap_or(0);
                let heal = c.get("heal").and_then(Value::as_i64).unwrap_or(0);
                if heal > 0 {
                    row.data.wounds = (row.data.wounds - heal).max(0);
                }
                if c.get("gamble").and_then(Value::as_bool).unwrap_or(false) {
                    let mut rng = seeded_rng(row.data.seed, &format!("gamble:{node_id}"));
                    if rng.gen_range(2) == 0 {
                        row.data.run_coins += 30;
                    } else {
                        row.data.wounds += 1;
                    }
                }
                if c.get("relic").and_then(Value::as_bool).unwrap_or(false) {
                    if let Some(ro) = relic_offer(g, &row.data, &node_id) {
                        row.data.offer = Some(ro);
                    } else {
                        resolve_offer(&mut row.data);
                    }
                } else if c.get("trim").and_then(Value::as_bool).unwrap_or(false) {
                    row.data.offer = Some(trim_offer(&row.data, &node_id));
                } else if c.get("bundle").and_then(Value::as_bool).unwrap_or(false)
                    || c.get("upgrade").and_then(Value::as_bool).unwrap_or(false)
                {
                    row.data.offer = Some(bundle_offer(cd, &row.data, &node_id, "event"));
                } else {
                    resolve_offer(&mut row.data);
                }
            } else {
                resolve_offer(&mut row.data);
            }
        }
        "relic" => {
            row.data.relics.push(chosen[0].id.clone());
            resolve_offer(&mut row.data);
        }
        _ => {
            for opt in &chosen {
                add_cards_to_deck(&mut row.data, opt);
            }
            resolve_offer(&mut row.data);
        }
    }
    save_row(pool, user_key, &row).await?;
    Ok(run_view(cd, &row))
}

pub async fn abandon(pool: &SqlitePool, cd: &CareerData, user_key: &str, now: i64) -> Result<Value, String> {
    let mut row = active_run_row(pool, user_key).await?;
    row.state = "abandoned".into();
    row.ended = Some(now);
    save_row(pool, user_key, &row).await?;
    Ok(run_view(cd, &row))
}

pub struct PlayPlan {
    pub run_id: String,
    pub node_id: Option<String>,
    pub boss_number: usize,
    pub boss: ResolvedBoss,
    pub commander: Option<RunCard>,
    pub plane_chase: bool,
    pub player_deck: Value,
    pub player_twists: Option<Value>,
}

pub async fn plan_for_play(pool: &SqlitePool, cd: &CareerData, user_key: &str) -> Result<PlayPlan, String> {
    let row = active_run_row(pool, user_key).await?;
    if row.data.offer.is_some() {
        return Err("Make your pick before the next game.".into());
    }
    let (node_id, boss_number, boss) = match mode_of(&row.data) {
        MODE_CLASSIC => {
            let list = cd.gauntlet.get("bosses").and_then(Value::as_array).cloned().unwrap_or_default();
            let idx = (row.wins as usize).min(list.len().saturating_sub(1));
            let bv =
                list.get(idx).cloned().unwrap_or_else(|| json!({"name": "Boss", "deck": "white-1.dck", "skill": 2}));
            (
                None,
                row.wins as usize + 1,
                ResolvedBoss {
                    name: bv.get("name").and_then(Value::as_str).unwrap_or("Boss").to_string(),
                    deck_spec: bv.get("deck").and_then(Value::as_str).unwrap_or("white-1.dck").to_string(),
                    skill: bv.get("skill").and_then(Value::as_i64).unwrap_or(2),
                    twists: bv.get("twists").filter(|v| v.is_object()).cloned(),
                    cover: bv.get("deck").and_then(Value::as_str).and_then(|d| boss_cover(cd, d)),
                    skirmish: false,
                    second_name: None,
                    second_deck_spec: None,
                },
            )
        }
        MODE_MAP => {
            let here = find_node(&row.data, row.data.at.as_deref())
                .filter(|n| is_fight(&n.node_type) && !row.data.cleared.contains(&n.id))
                .ok_or_else(|| "Choose where to go on the map first.".to_string())?;
            (Some(here.id.clone()), here.row + 1, map_opponent(cd, &row.data, here))
        }
        MODE_BOSS_RUSH => {
            let rlen = roster_order(cd).len();
            if rlen > 0 && row.wins as usize >= rlen {
                return Err("Every boss is beaten.".into());
            }
            (None, row.wins as usize + 1, line_opponent(cd, &row.data, row.wins as usize))
        }
        _ => (None, row.wins as usize + 1, line_opponent(cd, &row.data, row.wins as usize)),
    };

    let main_cards: Vec<Value> = row
        .data
        .deck
        .iter()
        .map(|c| {
            let mut m = serde_json::Map::new();
            m.insert("cardName".into(), json!(c.name));
            if let Some(sc) = &c.set_code {
                m.insert("setCode".into(), json!(sc));
            }
            if let Some(cn) = &c.card_number {
                m.insert("cardNumber".into(), json!(cn));
            }
            m.insert("amount".into(), json!(c.amount));
            Value::Object(m)
        })
        .collect();
    let mut sideboard = Vec::new();
    if let Some(cmd) = &row.data.commander {
        let mut m = serde_json::Map::new();
        m.insert("cardName".into(), json!(cmd.name));
        if let Some(sc) = &cmd.set_code {
            m.insert("setCode".into(), json!(sc));
        }
        if let Some(cn) = &cmd.card_number {
            m.insert("cardNumber".into(), json!(cn));
        }
        m.insert("amount".into(), json!(1));
        sideboard.push(Value::Object(m));
    }
    let deck_name = row
        .data
        .commander
        .as_ref()
        .map(|c| format!("{} Gauntlet", c.name))
        .unwrap_or_else(|| "Gauntlet run".to_string());
    Ok(PlayPlan {
        run_id: row.id,
        node_id,
        boss_number,
        boss,
        commander: row.data.commander.clone(),
        plane_chase: row.data.plane_chase,
        player_deck: json!({"name": deck_name, "cards": main_cards, "sideboard": sideboard}),
        player_twists: player_twists(cd, &row.data),
    })
}

pub async fn record_match_result(
    pool: &SqlitePool,
    cd: &CareerData,
    user_key: &str,
    run_id: &str,
    expected_node: Option<&str>,
    won: bool,
    now: i64,
) {
    let Ok(mut tx) = pool.begin().await else { return };
    let db_row = sqlx::query(
        "SELECT id, started, ended, state, wins, losses, data FROM runs \
         WHERE id = ? AND user = ? AND kind = ? AND state = 'active'",
    )
    .bind(run_id)
    .bind(user_key)
    .bind(KIND)
    .fetch_optional(&mut *tx)
    .await
    .ok()
    .flatten();
    let Some(db_row) = db_row else { return };
    let Some(mut row) = load_row_from_db(&db_row) else { return };
    if row.state != "active" {
        return;
    }
    let prev_wins = row.wins;
    let prev_losses = row.losses;
    let g = &cd.gauntlet;
    let mode = mode_of(&row.data).to_string();
    let max_wins = rules_max_wins(g);

    if mode == MODE_MAP {
        if let Some(exp) = expected_node {
            if row.data.at.as_deref() != Some(exp) {
                return;
            }
        }
        if let Some(at) = row.data.at.as_deref() {
            if row.data.cleared.iter().any(|c| c == at) {
                return;
            }
        }
    }

    let mut pay_wins: Option<i64> = None;
    let mut won_boss = false;
    let mut cleared_asc: Option<i64> = None;

    if won {
        row.wins += 1;
        let purse = has_run_rule(g, &row.data, "purse");
        if mode == MODE_MAP {
            if let Some(at) = row.data.at.clone() {
                if let Some(ntype) = find_node(&row.data, Some(&at)).map(|n| n.node_type.clone()) {
                    if !row.data.cleared.contains(&at) {
                        row.data.cleared.push(at.clone());
                    }
                    let coins = if ntype == ELITE {
                        rules_map_i64(g, "eliteCoins", 30)
                    } else {
                        rules_map_i64(g, "fightCoins", 20)
                    } + if purse { 10 } else { 0 };
                    row.data.run_coins += coins;
                    if ntype == BOSS {
                        row.state = "won".into();
                        row.ended = Some(now);
                        won_boss = true;
                        cleared_asc = Some(row.data.ascension + 1);
                        pay_wins = Some(row.wins.max(max_wins));
                    } else if ntype == ELITE {
                        if !has_run_rule(g, &row.data, "bandages") {
                            row.data.wounds += 1;
                        }
                        row.data.offer =
                            relic_offer(g, &row.data, &at).or_else(|| Some(bundle_offer(cd, &row.data, &at, "bundle")));
                    } else {
                        row.data.offer = Some(bundle_offer(cd, &row.data, &at, "bundle"));
                    }
                }
            }
        } else if mode == MODE_CLASSIC {
            if row.wins >= max_wins {
                row.state = "won".into();
                row.ended = Some(now);
                won_boss = true;
                pay_wins = Some(row.wins);
            } else {
                row.data.offer = Some(bundle_offer(cd, &row.data, &format!("classic-{}", row.wins), "bundle"));
            }
        } else {
            row.data.run_coins += rules_map_i64(g, "fightCoins", 20) + if purse { 10 } else { 0 };
            let rlen = roster_order(cd).len() as i64;
            if mode == MODE_BOSS_RUSH && rlen > 0 && row.wins >= rlen {
                row.state = "won".into();
                row.ended = Some(now);
                pay_wins = Some(max_wins);
            } else if mode == MODE_ENDLESS {
                row.data.offer = Some(bundle_offer(cd, &row.data, &format!("endless-{}", row.wins), "bundle"));
            }
        }
    } else {
        row.losses += 1;
        row.state = "lost".into();
        row.ended = Some(now);
        pay_wins = Some(row.wins.min(max_wins));
    }

    let Ok(serialized) = serde_json::to_string(&row.data) else { return };
    let updated = sqlx::query(
        "UPDATE runs SET ended = ?, state = ?, wins = ?, losses = ?, data = ? \
         WHERE id = ? AND user = ? AND kind = ? AND state = 'active' AND wins = ? AND losses = ?",
    )
    .bind(row.ended)
    .bind(&row.state)
    .bind(row.wins)
    .bind(row.losses)
    .bind(serialized)
    .bind(&row.id)
    .bind(user_key)
    .bind(KIND)
    .bind(prev_wins)
    .bind(prev_losses)
    .execute(&mut *tx)
    .await
    .map(|r| r.rows_affected() == 1)
    .unwrap_or(false);
    if !updated {
        return;
    }
    if won_boss {
        add_stat_tx(&mut tx, user_key, "gauntlets_won", 1).await;
    }
    if let Some(asc) = cleared_asc {
        max_stat_tx(&mut tx, user_key, "gauntlet_ascension_cleared", asc).await;
    }
    if let Some(pw) = pay_wins {
        pay_reward_tier_tx(&mut tx, user_key, g, pw).await;
    }
    max_stat_tx(&mut tx, user_key, "gauntlet_best", row.wins).await;
    let _ = tx.commit().await;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_pool_cards() -> Vec<LimitedCard> {
        let mut cards = Vec::new();
        for (ci, bit) in [1u8, 2, 4, 8, 16].iter().enumerate() {
            for k in 0..10 {
                cards.push(LimitedCard {
                    id: format!("c-{ci}-{k}"),
                    name: format!("Card-{ci}-{k}"),
                    set_code: "FDN".into(),
                    card_number: format!("{}", ci * 10 + k + 1),
                    rarity: if k == 0 { "RARE" } else { "COMMON" }.into(),
                    mana_value: (k % 5) as i32 + 1,
                    colors: *bit,
                    is_land: false,
                    is_creature: k % 2 == 0,
                });
            }
        }
        cards
    }

    #[test]
    fn gauntlet_draft_builds_two_40_card_pair_offers_after_three_packs() {
        let pool = test_pool_cards();
        let offer = built_draft_offer(&pool, "FDN", 42);
        assert_eq!(offer.kind, "start");
        assert_eq!(offer.pick, 1);
        assert_eq!(offer.options.len(), 2);
        for opt in &offer.options {
            let total: i64 = opt.cards.iter().map(|c| c.amount).sum();
            assert_eq!(total, 40, "coach draft option {} must have 40 cards, got {total}", opt.id);
        }
    }

    #[test]
    fn gauntlet_draft_step_rotates_and_completes_pack() {
        let sample = test_pool_cards();
        let packs: Vec<Vec<LimitedCard>> = (0..DRAFT_SEATS).map(|s| sample[s..s + 3].to_vec()).collect();
        let mut state = GauntletDraftState { round: 1, pick: 1, packs, pools: vec![Vec::new(); DRAFT_SEATS] };
        for _ in 0..3 {
            let picked = state.packs[0].remove(0);
            state.pools[0].push(picked);
            for seat in 1..DRAFT_SEATS {
                let bi = bot_pick_index(&state.packs[seat], &state.pools[seat]);
                let bc = state.packs[seat].remove(bi);
                state.pools[seat].push(bc);
            }
            state.packs.rotate_right(1);
            state.pick += 1;
        }
        assert_eq!(state.pools[0].len(), 3);
        assert!(state.packs[0].is_empty());
        assert_eq!(state.pick, 4);
    }

    #[tokio::test]
    async fn record_match_result_checks_expected_node_and_prevents_double_credit() {
        use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};

        let opts = SqliteConnectOptions::new().in_memory(true).shared_cache(false);
        let pool = SqlitePoolOptions::new().max_connections(1).connect_with(opts).await.unwrap();
        for stmt in [
            "CREATE TABLE profile (user TEXT PRIMARY KEY, created INTEGER NOT NULL, starter TEXT NOT NULL DEFAULT '', coins INTEGER NOT NULL DEFAULT 0, xp INTEGER NOT NULL DEFAULT 0, wins INTEGER NOT NULL DEFAULT 0, losses INTEGER NOT NULL DEFAULT 0, wc_common INTEGER NOT NULL DEFAULT 0, wc_uncommon INTEGER NOT NULL DEFAULT 0, wc_rare INTEGER NOT NULL DEFAULT 0, wc_mythic INTEGER NOT NULL DEFAULT 0, pack_tokens INTEGER NOT NULL DEFAULT 0)",
            "CREATE TABLE runs (id TEXT PRIMARY KEY, user TEXT NOT NULL, kind TEXT NOT NULL, started INTEGER NOT NULL, ended INTEGER, state TEXT NOT NULL, wins INTEGER NOT NULL DEFAULT 0, losses INTEGER NOT NULL DEFAULT 0, data TEXT NOT NULL)",
            "CREATE TABLE stats (user TEXT NOT NULL, counter TEXT NOT NULL, value INTEGER NOT NULL, PRIMARY KEY (user, counter))",
        ] {
            sqlx::query(stmt).execute(&pool).await.unwrap();
        }
        sqlx::query("INSERT INTO profile (user, created, coins) VALUES ('alice', 1, 500)")
            .execute(&pool)
            .await
            .unwrap();
        let data_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../data/career");
        let cd = CareerData::load(Some(&data_dir), None);
        let started = start(&pool, &cd, None, "alice", Some(&json!({})), 1000).await.unwrap();
        let opts_ids: Vec<String> = started["offer"]["options"]
            .as_array()
            .unwrap()
            .iter()
            .take(2)
            .map(|o| o["id"].as_str().unwrap().to_string())
            .collect();
        let picked = pick(&pool, &cd, None, "alice", &opts_ids).await.unwrap();
        let node_id = picked["choices"][0].as_str().unwrap().to_string();
        move_to(&pool, &cd, "alice", &node_id).await.unwrap();
        let plan = plan_for_play(&pool, &cd, "alice").await.unwrap();
        assert_eq!(plan.node_id.as_deref(), Some(node_id.as_str()));

        // Stale/wrong node ID is rejected
        record_match_result(&pool, &cd, "alice", &plan.run_id, Some("wrong-node"), true, 2000).await;
        let wins_after_wrong: i64 =
            sqlx::query_scalar("SELECT wins FROM runs WHERE id = ?").bind(&plan.run_id).fetch_one(&pool).await.unwrap();
        assert_eq!(wins_after_wrong, 0);

        // Correct node credits once; replay on same node does not double-credit
        record_match_result(&pool, &cd, "alice", &plan.run_id, Some(&node_id), true, 2001).await;
        record_match_result(&pool, &cd, "alice", &plan.run_id, Some(&node_id), true, 2002).await;
        let wins_after_double: i64 =
            sqlx::query_scalar("SELECT wins FROM runs WHERE id = ?").bind(&plan.run_id).fetch_one(&pool).await.unwrap();
        assert_eq!(wins_after_double, 1);
    }
}
