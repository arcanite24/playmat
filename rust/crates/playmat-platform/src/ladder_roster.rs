//! Ranked ladder bot roster (`data/ladder/bots.json`), deck resolution,
//! Career League config (`data/league/league.json`), Glicko-2 rating math,
//! and anti-stuck, deck-diverse matchmaking ported from Java's
//! `BotRoster`, `LadderRatings`, `RankedMatchmaker`, and `Glicko2`.

use crate::career_content::parse_dck;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::RwLock;

pub const START_OPEN: f64 = 1200.0;
pub const START_LEAGUE: f64 = 1000.0;
pub const START_VOLATILITY: f64 = 0.06;
pub const PLAYER_MIN_RD: f64 = 50.0;
pub const BOT_MIN_RD: f64 = 30.0;
pub const MAX_RD: f64 = 350.0;
pub const BELOW: f64 = 100.0;
pub const ABOVE: f64 = 50.0;
pub const WIDEN: f64 = 50.0;
pub const MIN_DISTINCT_DECKS: usize = 8;
pub const HISTORY_LIMIT: usize = 15;
pub const LOSS_DECK_COOLDOWN: usize = 4;
pub const RECENT_DECK_COOLDOWN: usize = 3;
pub const RATING_SIGMA: f64 = 90.0;
pub const MAX_IDLE_PERIODS: i64 = 365;
pub const DAY_MS: i64 = 24 * 60 * 60 * 1000;

static RNG_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Returns a uniform float in `[0.0, 1.0)` mixed from UUIDv4 entropy and an atomic counter.
pub fn random_unit() -> f64 {
    let mut x = uuid::Uuid::new_v4().as_u128() as u64;
    let c = RNG_COUNTER.fetch_add(1, Ordering::Relaxed);
    x ^= c.wrapping_mul(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^= x >> 31;
    ((x >> 11) as f64) / ((1u64 << 53) as f64)
}

pub fn random_index(len: usize) -> usize {
    if len <= 1 {
        return 0;
    }
    ((random_unit() * (len as f64)) as usize).min(len - 1)
}

pub fn shuffle<T>(slice: &mut [T]) {
    if slice.len() <= 1 {
        return;
    }
    for i in (1..slice.len()).rev() {
        let j = random_index(i + 1);
        slice.swap(i, j);
    }
}

/// Resolves the queue a bot's `queues` filter checks (`bo3` and `pod` share `open`).
pub fn bot_queue(queue: &str) -> &str {
    match queue {
        "bo3" | "pod" => "open",
        other => other,
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct Persona {
    pub name: Option<String>,
    pub avatar: Option<String>,
    pub sleeve: Option<String>,
    pub playmat: Option<String>,
    pub frame: Option<String>,
    pub title: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct LadderBot {
    pub id: String,
    pub format: String,
    #[serde(default)]
    pub deck: Option<String>,
    #[serde(default, rename = "deckName")]
    pub deck_name: Option<String>,
    #[serde(default)]
    pub colors: Option<String>,
    #[serde(default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub archetype: Option<String>,
    #[serde(default)]
    pub tier: Option<String>,
    #[serde(default)]
    pub playbook: Option<String>,
    #[serde(default)]
    pub tagline: Option<String>,
    #[serde(default, rename = "keyCards")]
    pub key_cards: Vec<String>,
    #[serde(default)]
    pub queues: Vec<String>,
    #[serde(default)]
    pub skill: i64,
    #[serde(default)]
    pub search: Option<String>,
    #[serde(default)]
    pub ai: Option<String>,
    #[serde(default)]
    pub generation: i64,
    #[serde(default)]
    pub retired: bool,
    #[serde(default)]
    pub prior: i64,
    #[serde(default)]
    pub persona: Option<Persona>,
    #[serde(default)]
    pub rating: Option<i64>,
    #[serde(default)]
    pub rd: Option<i64>,
    #[serde(default)]
    pub games: Option<i64>,
    #[serde(default)]
    pub won: Option<i64>,
    #[serde(default)]
    pub drew: Option<i64>,
    #[serde(default)]
    pub lost: Option<i64>,
}

impl LadderBot {
    pub fn plays(&self, queue: &str) -> bool {
        if self.retired {
            return false;
        }
        let target = bot_queue(queue);
        self.queues.is_empty() || self.queues.iter().any(|q| q == target)
    }

    pub fn calibrated(&self) -> bool {
        self.rating.is_some() && self.games.unwrap_or(0) > 0
    }

    pub fn start_rating(&self) -> GlickoRating {
        if self.calibrated() {
            GlickoRating {
                rating: self.rating.unwrap_or(self.prior) as f64,
                rd: self.rd.unwrap_or(MAX_RD as i64) as f64,
                volatility: START_VOLATILITY,
            }
        } else {
            GlickoRating {
                rating: if self.prior > 0 { self.prior as f64 } else { START_OPEN },
                rd: MAX_RD,
                volatility: START_VOLATILITY,
            }
        }
    }

    pub fn deck_key(&self) -> &str {
        self.deck.as_deref().filter(|s| !s.is_empty()).unwrap_or(&self.id)
    }

    pub fn display_name(&self) -> &str {
        self.persona
            .as_ref()
            .and_then(|p| p.name.as_deref())
            .filter(|s| !s.trim().is_empty())
            .or_else(|| self.deck_name.as_deref().filter(|s| !s.trim().is_empty()))
            .unwrap_or(&self.id)
    }

    /// Exact port of `BotRoster.Bot.effectiveArchetype()`.
    pub fn effective_archetype(&self) -> String {
        if let Some(a) = self.archetype.as_deref().filter(|s| !s.is_empty()) {
            return a.to_string();
        }
        let text = format!("{} {}", self.deck_name.as_deref().unwrap_or(""), self.deck.as_deref().unwrap_or(""))
            .to_ascii_lowercase();
        if text.contains("burn") {
            "burn".into()
        } else if text.contains("control") {
            "control".into()
        } else if text.contains("sacrifice") || text.contains("aristocrat") {
            "sacrifice".into()
        } else if text.contains("reanimat")
            || text.contains("goryo")
            || text.contains("grave")
            || text.contains("phoenix")
            || text.contains("greasefang")
            || text.contains("dredge")
        {
            "graveyard".into()
        } else if text.contains("combo")
            || text.contains("storm")
            || text.contains("living-end")
            || text.contains("rhinos")
        {
            "combo".into()
        } else if text.contains("ramp")
            || text.contains("landfall")
            || text.contains("tron")
            || text.contains("devotion")
            || text.contains("domain")
        {
            "ramp".into()
        } else if text.contains("tempo")
            || text.contains("prowess")
            || text.contains("spirits")
            || text.contains("skies")
            || text.contains("merfolk")
            || text.contains("rogue")
            || text.contains("spellementals")
        {
            "tempo".into()
        } else if text.contains("aggro")
            || text.contains("weenie")
            || text.contains("mono-red")
            || text.contains("red line")
            || text.contains("red deck wins")
            || text.contains("zoo")
            || text.contains("lizards")
        {
            "aggro".into()
        } else if text.contains("humans")
            || text.contains("vampires")
            || text.contains("angels")
            || text.contains("dragons")
            || text.contains("elves")
            || text.contains("goblins")
        {
            "tribal".into()
        } else {
            "midrange".into()
        }
    }

    /// Exact port of `BotRoster.Bot.effectiveTier()`.
    pub fn effective_tier(&self) -> String {
        if let Some(t) = self.tier.as_deref().filter(|s| !s.is_empty()) {
            return t.to_string();
        }
        match self.kind.as_deref().unwrap_or("") {
            "meta" | "act3" => "meta".into(),
            "tier2" | "act2" => "tier2".into(),
            "rogue" => "rogue".into(),
            "budget" => "budget".into(),
            _ => "starter".into(),
        }
    }

    pub fn to_opponent_json(&self) -> Value {
        let p = self.persona.as_ref();
        let mut obj = serde_json::Map::new();
        obj.insert("botId".into(), json!(self.id));
        obj.insert("name".into(), json!(self.display_name()));
        if let Some(p) = p {
            if let Some(v) = &p.avatar {
                obj.insert("avatar".into(), json!(v));
            }
            if let Some(v) = &p.sleeve {
                obj.insert("sleeve".into(), json!(v));
            }
            if let Some(v) = &p.playmat {
                obj.insert("playmat".into(), json!(v));
            }
            if let Some(v) = &p.frame {
                obj.insert("frame".into(), json!(v));
            }
            if let Some(v) = &p.title {
                obj.insert("title".into(), json!(v));
            }
        }
        if let Some(v) = &self.deck_name {
            obj.insert("deckName".into(), json!(v));
        }
        if let Some(v) = &self.colors {
            obj.insert("colors".into(), json!(v));
        }
        if let Some(v) = &self.search {
            obj.insert("search".into(), json!(v));
        }
        obj.insert("archetype".into(), json!(self.effective_archetype()));
        obj.insert("tier".into(), json!(self.effective_tier()));
        if let Some(v) = &self.tagline {
            obj.insert("tagline".into(), json!(v));
        }
        obj.insert("keyCards".into(), json!(self.key_cards));
        Value::Object(obj)
    }

    pub fn to_blind_opponent_json(&self, vs_won: i64, vs_lost: i64) -> Value {
        let mut v = self.to_opponent_json();
        if let Some(obj) = v.as_object_mut() {
            obj.insert("vsWon".into(), json!(vs_won));
            obj.insert("vsLost".into(), json!(vs_lost));
            obj.insert("deckHidden".into(), json!(true));
            obj.insert("deckName".into(), Value::Null);
            obj.insert("colors".into(), Value::Null);
            obj.insert("keyCards".into(), Value::Null);
        }
        v
    }
}

#[derive(Debug, Deserialize)]
struct RosterFile {
    #[serde(default)]
    anchors: HashMap<String, String>,
    #[serde(default)]
    bots: Vec<LadderBot>,
}

pub struct BotRoster {
    pub ladder_dir: Option<PathBuf>,
    pub career_dir: Option<PathBuf>,
    #[allow(dead_code)]
    pub anchors: HashMap<String, String>,
    bots: Vec<LadderBot>,
    by_id: HashMap<String, usize>,
    personas_by_name: HashMap<String, Persona>,
    colors_by_deck: HashMap<String, String>,
    deck_cache: RwLock<HashMap<String, Value>>,
}

impl BotRoster {
    pub fn load(ladder_dir: Option<PathBuf>, career_dir: Option<PathBuf>) -> Self {
        let mut bots = Vec::new();
        let mut anchors = HashMap::new();
        if let Some(dir) = &ladder_dir {
            let path = dir.join("bots.json");
            if let Ok(raw) = std::fs::read_to_string(&path) {
                match serde_json::from_str::<RosterFile>(&raw) {
                    Ok(file) => {
                        anchors = file.anchors;
                        bots = file.bots;
                    }
                    Err(e) => {
                        tracing::error!("Ladder: failed to parse {}: {e}", path.display());
                    }
                }
            }
        }
        let mut by_id = HashMap::with_capacity(bots.len());
        let mut personas_by_name: HashMap<String, Persona> = HashMap::new();
        let mut colors_by_deck: HashMap<String, String> = HashMap::new();
        for (idx, bot) in bots.iter().enumerate() {
            by_id.insert(bot.id.clone(), idx);
            if let Some(persona) = &bot.persona {
                if let Some(name) = persona.name.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                    personas_by_name.entry(name.to_lowercase()).or_insert_with(|| persona.clone());
                }
            }
            if let (Some(deck), Some(colors)) =
                (bot.deck.as_deref().filter(|s| !s.is_empty()), bot.colors.as_deref().filter(|s| !s.is_empty()))
            {
                colors_by_deck.entry(deck.to_string()).or_insert_with(|| colors.to_string());
            }
        }
        Self {
            ladder_dir,
            career_dir,
            anchors,
            bots,
            by_id,
            personas_by_name,
            colors_by_deck,
            deck_cache: RwLock::new(HashMap::new()),
        }
    }

    pub fn is_loaded(&self) -> bool {
        !self.bots.is_empty()
    }

    pub fn bot(&self, id: &str) -> Option<&LadderBot> {
        self.by_id.get(id).and_then(|&idx| self.bots.get(idx))
    }

    pub fn bots_for(&self, format: &str, queue: &str) -> Vec<&LadderBot> {
        let mut out: Vec<&LadderBot> = self.bots.iter().filter(|b| b.format == format && b.plays(queue)).collect();
        out.sort_by(|a, b| a.start_rating().rating.total_cmp(&b.start_rating().rating).then_with(|| a.id.cmp(&b.id)));
        out
    }

    pub fn colors_for_deck(&self, deck_path: &str) -> &str {
        self.colors_by_deck.get(deck_path).map(String::as_str).unwrap_or("")
    }

    pub fn persona_look_by_name(&self, name: &str) -> Option<Value> {
        let key = name.trim().to_lowercase();
        if key.is_empty() {
            return None;
        }
        let p = self.personas_by_name.get(&key)?;
        Some(json!({
            "name": p.name.as_deref().unwrap_or(name),
            "avatar": p.avatar,
            "sleeve": p.sleeve,
            "cloth": p.playmat,
            "frame": p.frame,
            "title": p.title,
        }))
    }

    pub fn load_deck_path(&self, deck_path: &str, fallback_name: &str) -> Result<Value, String> {
        if let Some(cached) = self.deck_cache.read().unwrap().get(deck_path) {
            return Ok(cached.clone());
        }
        let file = resolve_deck_file(deck_path, self.ladder_dir.as_deref(), self.career_dir.as_deref())
            .ok_or_else(|| format!("Deck file not found: {deck_path}"))?;
        let text =
            std::fs::read_to_string(&file).map_err(|e| format!("Failed to read deck {}: {e}", file.display()))?;
        let parsed = parse_dck(&text, fallback_name);
        let has_cards = parsed.get("cards").and_then(Value::as_array).is_some_and(|a| !a.is_empty());
        if !has_cards {
            return Err(format!("Deck file is empty: {deck_path}"));
        }
        self.deck_cache.write().unwrap().insert(deck_path.to_string(), parsed.clone());
        Ok(parsed)
    }

    pub fn load_bot_deck(&self, bot: &LadderBot) -> Result<Value, String> {
        let path =
            bot.deck.as_deref().filter(|s| !s.is_empty()).ok_or_else(|| format!("Bot {} has no deck path", bot.id))?;
        let fallback = bot.deck_name.as_deref().unwrap_or(&bot.id);
        self.load_deck_path(path, fallback)
    }

    pub fn load_career_starter(&self, starter_path: &str) -> Result<Value, String> {
        let fallback = Path::new(starter_path).file_stem().and_then(|s| s.to_str()).unwrap_or(starter_path);
        self.load_deck_path(starter_path, fallback)
    }
}

fn resolve_deck_file(deck_path: &str, ladder_dir: Option<&Path>, career_dir: Option<&Path>) -> Option<PathBuf> {
    let cleaned = deck_path.trim().trim_start_matches('/');
    if cleaned.is_empty() || cleaned.contains("..") {
        return None;
    }
    if let Some(rel) = cleaned.strip_prefix("ladder/") {
        if let Some(ldir) = ladder_dir {
            let p = ldir.join("decks").join(rel);
            if p.is_file() {
                return Some(p);
            }
        }
        return None;
    }
    if let Some(ldir) = ladder_dir {
        let p = ldir.join("decks").join(cleaned);
        if p.is_file() {
            return Some(p);
        }
    }
    if let Some(cdir) = career_dir {
        let p = cdir.join("campaigns").join("decks").join(cleaned);
        if p.is_file() {
            return Some(p);
        }
        let alt = cdir.join(cleaned);
        if alt.is_file() {
            return Some(alt);
        }
    }
    None
}

pub fn resolve_ladder_dir() -> Option<PathBuf> {
    if let Ok(env_dir) = std::env::var("XMAGE_PLATFORM_LADDER_DIR") {
        let trimmed = env_dir.trim();
        if !trimmed.is_empty() {
            let p = PathBuf::from(trimmed);
            if p.join("bots.json").is_file() {
                return Some(p);
            }
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        for rel in ["data/ladder", "Mage.Server/src/main/resources/ladder"] {
            let mut dir = Some(cwd.as_path());
            for _ in 0..6 {
                let Some(base) = dir else { break };
                let candidate = base.join(rel);
                if candidate.join("bots.json").is_file() {
                    return Some(candidate);
                }
                dir = base.parent();
            }
        }
    }
    let deployed = PathBuf::from("/opt/xmage/data/ladder");
    if deployed.join("bots.json").is_file() {
        return Some(deployed);
    }
    None
}

pub fn resolve_league_path() -> Option<PathBuf> {
    if let Ok(env_path) = std::env::var("XMAGE_PLATFORM_LEAGUE_CONFIG") {
        let trimmed = env_path.trim();
        if !trimmed.is_empty() {
            let p = PathBuf::from(trimmed);
            if p.is_file() {
                return Some(p);
            }
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        for rel in ["data/league/league.json", "Mage.Server/src/main/resources/league/league.json"] {
            let mut dir = Some(cwd.as_path());
            for _ in 0..6 {
                let Some(base) = dir else { break };
                let candidate = base.join(rel);
                if candidate.is_file() {
                    return Some(candidate);
                }
                dir = base.parent();
            }
        }
    }
    let deployed = PathBuf::from("/opt/xmage/data/league/league.json");
    if deployed.is_file() {
        return Some(deployed);
    }
    None
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct PackWildcards {
    #[serde(default, rename = "rareEvery")]
    pub rare_every: i64,
    #[serde(default, rename = "mythicEvery")]
    pub mythic_every: i64,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct SeasonEndReward {
    #[serde(default)]
    pub packs: i64,
    #[serde(default)]
    pub mythic: i64,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct LeagueFormatConfig {
    #[serde(default)]
    pub starters: Vec<String>,
    #[serde(default, rename = "starterCount")]
    pub starter_count: usize,
    #[serde(default)]
    pub packs: i64,
    #[serde(default)]
    pub mixed: bool,
}

impl LeagueFormatConfig {
    pub fn required_starters(&self) -> usize {
        if self.starter_count > 0 {
            self.starter_count
        } else {
            2
        }
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct LeagueConfig {
    #[serde(default, rename = "startWildcards")]
    pub start_wildcards: HashMap<String, i64>,
    #[serde(default, rename = "packWildcards")]
    pub pack_wildcards: PackWildcards,
    #[serde(default, rename = "seasonEnd")]
    pub season_end: HashMap<String, SeasonEndReward>,
    #[serde(default)]
    pub formats: Vec<(String, LeagueFormatConfig)>,
}

#[derive(Debug, Clone, Deserialize)]
struct RawLeagueConfig {
    #[serde(default, rename = "startWildcards")]
    start_wildcards: HashMap<String, i64>,
    #[serde(default, rename = "packWildcards")]
    pack_wildcards: PackWildcards,
    #[serde(default, rename = "seasonEnd")]
    season_end: HashMap<String, SeasonEndReward>,
    #[serde(default)]
    formats: serde_json::Map<String, Value>,
}

impl LeagueConfig {
    pub fn load(path: Option<&Path>) -> Self {
        let Some(p) = path else {
            return Self::default();
        };
        let Ok(raw) = std::fs::read_to_string(p) else {
            return Self::default();
        };
        let Ok(parsed) = serde_json::from_str::<RawLeagueConfig>(&raw) else {
            tracing::error!("League: failed to parse {}", p.display());
            return Self::default();
        };
        let mut formats = Vec::new();
        for (name, val) in parsed.formats {
            if let Ok(cfg) = serde_json::from_value::<LeagueFormatConfig>(val) {
                formats.push((name, cfg));
            }
        }
        Self {
            start_wildcards: parsed.start_wildcards,
            pack_wildcards: parsed.pack_wildcards,
            season_end: parsed.season_end,
            formats,
        }
    }

    pub fn format(&self, name: &str) -> Option<&LeagueFormatConfig> {
        self.formats.iter().find(|(k, _)| k == name).map(|(_, v)| v)
    }

    pub fn start_wildcards_json(&self) -> Value {
        json!({
            "common": self.start_wildcards.get("common").copied().unwrap_or(0),
            "uncommon": self.start_wildcards.get("uncommon").copied().unwrap_or(0),
            "rare": self.start_wildcards.get("rare").copied().unwrap_or(0),
            "mythic": self.start_wildcards.get("mythic").copied().unwrap_or(0),
        })
    }

    pub fn track_wildcard(&self, pack_number: i64) -> Option<&'static str> {
        if pack_number <= 0 {
            return None;
        }
        if self.pack_wildcards.mythic_every > 0 && pack_number % self.pack_wildcards.mythic_every == 0 {
            return Some("mythic");
        }
        if self.pack_wildcards.rare_every > 0 && pack_number % self.pack_wildcards.rare_every == 0 {
            return Some("rare");
        }
        None
    }
}

#[derive(Debug, Clone, Copy)]
pub struct GlickoRating {
    pub rating: f64,
    pub rd: f64,
    pub volatility: f64,
}

impl Default for GlickoRating {
    fn default() -> Self {
        Self { rating: START_OPEN, rd: MAX_RD, volatility: START_VOLATILITY }
    }
}

const GLICKO_SCALE: f64 = 173.7178;
const GLICKO_TAU: f64 = 0.5;
const GLICKO_EPS: f64 = 1e-6;

fn glicko_g(phi: f64) -> f64 {
    1.0 / (1.0 + 3.0 * phi * phi / (std::f64::consts::PI * std::f64::consts::PI)).sqrt()
}

fn glicko_e(mu: f64, mu_j: f64, phi_j: f64) -> f64 {
    1.0 / (1.0 + (-glicko_g(phi_j) * (mu - mu_j)).exp())
}

/// Applies idle empty rating periods (`Glicko2.update` with empty result list).
pub fn glicko2_idle(mut r: GlickoRating, periods: i64, min_rd: f64) -> GlickoRating {
    let steps = periods.clamp(0, MAX_IDLE_PERIODS);
    for _ in 0..steps {
        if r.rd >= MAX_RD {
            break;
        }
        let phi = r.rd / GLICKO_SCALE;
        let phi_star = (phi * phi + r.volatility * r.volatility).sqrt();
        r.rd = (phi_star * GLICKO_SCALE).clamp(min_rd, MAX_RD);
    }
    r
}

/// Full single-game Glicko-2 update with Illinois volatility step matching `Glicko2.java`.
pub fn glicko2_update(player: GlickoRating, opp: GlickoRating, score: f64, min_rd: f64) -> GlickoRating {
    let mu = (player.rating - 1500.0) / GLICKO_SCALE;
    let phi = (player.rd / GLICKO_SCALE).max(0.05);
    let sigma = player.volatility.clamp(0.01, 0.5);
    let mu_j = (opp.rating - 1500.0) / GLICKO_SCALE;
    let phi_j = (opp.rd / GLICKO_SCALE).max(0.05);

    let g = glicko_g(phi_j);
    let e = glicko_e(mu, mu_j, phi_j);
    let v = 1.0 / (g * g * e * (1.0 - e)).max(1e-9);
    let delta = v * g * (score - e);

    let a = (sigma * sigma).ln();
    let f = |x: f64| -> f64 {
        let ex = x.exp();
        let num = ex * (delta * delta - phi * phi - v - ex);
        let den = 2.0 * (phi * phi + v + ex).powi(2);
        num / den - (x - a) / (GLICKO_TAU * GLICKO_TAU)
    };
    let mut big_a = a;
    let mut big_b = if delta * delta > phi * phi + v {
        (delta * delta - phi * phi - v).ln()
    } else {
        let mut k = 1.0;
        while f(a - k * GLICKO_TAU) < 0.0 && k < 100.0 {
            k += 1.0;
        }
        a - k * GLICKO_TAU
    };
    let mut fa = f(big_a);
    let mut fb = f(big_b);
    let mut iter = 0;
    while (big_b - big_a).abs() > GLICKO_EPS && iter < 100 {
        let big_c = big_a + (big_a - big_b) * fa / (fb - fa);
        let fc = f(big_c);
        if fc * fb <= 0.0 {
            big_a = big_b;
            fa = fb;
        } else {
            fa /= 2.0;
        }
        big_b = big_c;
        fb = fc;
        iter += 1;
    }
    let new_sigma = (big_a / 2.0).exp().clamp(0.01, 0.5);
    let phi_star = (phi * phi + new_sigma * new_sigma).sqrt();
    let new_phi = 1.0 / (1.0 / (phi_star * phi_star) + 1.0 / v).sqrt();
    let new_mu = mu + new_phi * new_phi * g * (score - e);
    GlickoRating {
        rating: (new_mu * GLICKO_SCALE + 1500.0).clamp(100.0, 3500.0),
        rd: (new_phi * GLICKO_SCALE).clamp(min_rd, MAX_RD),
        volatility: new_sigma,
    }
}

#[derive(Debug, Clone)]
pub struct RecentGame {
    pub bot: String,
    pub bot_deck: Option<String>,
    pub bot_archetype: Option<String>,
    pub status: String,
}

#[derive(Clone, Copy)]
pub struct Candidate<'a> {
    pub bot: &'a LadderBot,
    pub rating: GlickoRating,
}

fn is_closer(a: &Candidate<'_>, b: &Candidate<'_>, target: f64) -> bool {
    let da = (a.rating.rating - target).abs();
    let db = (b.rating.rating - target).abs();
    if (da - db).abs() > 1e-6 {
        da < db
    } else {
        a.bot.id < b.bot.id
    }
}

pub fn all_by_deck<'a>(
    bots: &[&'a LadderBot],
    bot_ratings: &HashMap<String, GlickoRating>,
    target: f64,
) -> Vec<Candidate<'a>> {
    let mut best: HashMap<&'a str, Candidate<'a>> = HashMap::new();
    for &bot in bots {
        let rating = bot_ratings.get(&bot.id).copied().unwrap_or_else(|| bot.start_rating());
        let c = Candidate { bot, rating };
        let key = bot.deck_key();
        match best.get(key) {
            Some(prev) if !is_closer(&c, prev, target) => {}
            _ => {
                best.insert(key, c);
            }
        }
    }
    let mut out: Vec<Candidate<'a>> = best.into_values().collect();
    out.sort_by(|a, b| a.rating.rating.total_cmp(&b.rating.rating).then_with(|| a.bot.id.cmp(&b.bot.id)));
    out
}

pub fn candidates_by_deck<'a>(
    bots: &[&'a LadderBot],
    bot_ratings: &HashMap<String, GlickoRating>,
    player_rating: f64,
    target_shift: f64,
    min_distinct_decks: usize,
) -> Vec<Candidate<'a>> {
    if bots.is_empty() {
        return Vec::new();
    }
    let total_decks: HashSet<&str> = bots.iter().map(|b| b.deck_key()).collect();
    let target = player_rating + target_shift;
    let want = min_distinct_decks.max(1).min(total_decks.len());
    let mut below = BELOW;
    let mut above = ABOVE;
    loop {
        let mut best: HashMap<&'a str, Candidate<'a>> = HashMap::new();
        for &bot in bots {
            let rating = bot_ratings.get(&bot.id).copied().unwrap_or_else(|| bot.start_rating());
            if rating.rating >= target - below && rating.rating <= target + above {
                let c = Candidate { bot, rating };
                let key = bot.deck_key();
                match best.get(key) {
                    Some(prev) if !is_closer(&c, prev, target) => {}
                    _ => {
                        best.insert(key, c);
                    }
                }
            }
        }
        if best.len() >= want || below >= 5000.0 {
            let mut out: Vec<Candidate<'a>> = best.into_values().collect();
            out.sort_by(|a, b| a.rating.rating.total_cmp(&b.rating.rating).then_with(|| a.bot.id.cmp(&b.bot.id)));
            return out;
        }
        below += WIDEN;
        above += WIDEN;
    }
}

fn consecutive_losses(recent: &[RecentGame]) -> usize {
    recent.iter().take_while(|g| g.status == "lost").count()
}

fn filter_candidates<'a>(
    candidates: &[Candidate<'a>],
    last_bot_id: Option<&str>,
    last_deck: Option<&str>,
    lost_decks: Option<&HashSet<String>>,
    recent_decks: Option<&HashSet<String>>,
) -> Vec<Candidate<'a>> {
    candidates
        .iter()
        .copied()
        .filter(|c| {
            let deck = c.bot.deck_key();
            if last_bot_id == Some(c.bot.id.as_str()) {
                return false;
            }
            if last_deck == Some(deck) {
                return false;
            }
            if lost_decks.is_some_and(|s| s.contains(deck)) {
                return false;
            }
            if recent_decks.is_some_and(|s| s.contains(deck)) {
                return false;
            }
            true
        })
        .collect()
}

/// Exact port of `RankedService.pickWithBracketProtection` + `RankedMatchmaker.pick`.
pub fn pick_opponent<'a>(
    roster: &'a BotRoster,
    format: &str,
    queue: &str,
    player_rating: f64,
    rank_idx: i64,
    recent: &[RecentGame],
    bot_ratings: &HashMap<String, GlickoRating>,
) -> Option<&'a LadderBot> {
    let bots = roster.bots_for(format, queue);
    if bots.is_empty() {
        return None;
    }

    // Commander Bronze/Silver bracket protection: avoid high-power meta combo decks.
    if format == "commander" && rank_idx <= 1 {
        let mut friendly: Vec<&LadderBot> = bots.iter().copied().filter(|b| b.effective_tier() != "meta").collect();
        if !friendly.is_empty() {
            let mut recent_decks = HashSet::new();
            for g in recent.iter().take(3) {
                if let Some(d) = g.bot_deck.as_deref().filter(|s| !s.is_empty()) {
                    recent_decks.insert(d.to_string());
                }
            }
            friendly.sort_by(|a, b| {
                let ra = bot_ratings.get(&a.id).copied().unwrap_or_else(|| a.start_rating()).rating;
                let rb = bot_ratings.get(&b.id).copied().unwrap_or_else(|| b.start_rating()).rating;
                (ra - player_rating).abs().total_cmp(&(rb - player_rating).abs())
            });
            let mut pool: Vec<&LadderBot> =
                friendly.iter().copied().filter(|b| !recent_decks.contains(b.deck_key())).take(6).collect();
            if pool.is_empty() {
                pool = friendly.into_iter().take(4).collect();
            }
            return Some(pool[random_index(pool.len())]);
        }
    }

    let loss_streak = consecutive_losses(recent);
    let target_shift = if loss_streak >= 2 { -25.0 * (loss_streak.min(3) as f64) } else { 0.0 };
    let target_rating = player_rating - 25.0 + target_shift;

    let window = candidates_by_deck(&bots, bot_ratings, player_rating, target_shift, MIN_DISTINCT_DECKS);
    if window.is_empty() {
        return None;
    }

    let mut last_bot_id: Option<&str> = None;
    let mut last_deck: Option<String> = None;
    let mut last_lost_arch: Option<String> = None;
    let mut last_colors = String::new();
    let mut lost_decks = HashSet::new();
    let mut recent_decks = HashSet::new();
    let mut recent_archs = HashSet::new();
    let mut seen_15_decks = HashSet::new();

    for (i, g) in recent.iter().enumerate() {
        let met = roster.bot(&g.bot);
        let deck = g
            .bot_deck
            .as_deref()
            .filter(|s| !s.is_empty() && !s.starts_with('{'))
            .map(str::to_string)
            .unwrap_or_else(|| met.map(|b| b.deck_key().to_string()).unwrap_or_else(|| g.bot.clone()));
        let arch = g
            .bot_archetype
            .as_deref()
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| met.map(LadderBot::effective_archetype).unwrap_or_default());
        let colors = met.and_then(|b| b.colors.as_deref()).unwrap_or("");
        if i == 0 {
            last_bot_id = Some(g.bot.as_str());
            last_deck = Some(deck.clone());
            last_colors = colors.to_string();
            if g.status == "lost" {
                last_lost_arch = Some(arch.clone());
            }
        }
        if i < LOSS_DECK_COOLDOWN && g.status == "lost" {
            lost_decks.insert(deck.clone());
        }
        if i < RECENT_DECK_COOLDOWN {
            recent_decks.insert(deck.clone());
        }
        if i < 2 && !arch.is_empty() {
            recent_archs.insert(arch);
        }
        seen_15_decks.insert(deck);
    }

    let fresh = filter_candidates(&window, last_bot_id, last_deck.as_deref(), Some(&lost_decks), Some(&recent_decks));
    let pool = if fresh.len() >= 2 {
        fresh
    } else {
        let no_loss = filter_candidates(&window, last_bot_id, last_deck.as_deref(), Some(&lost_decks), None);
        if !no_loss.is_empty() {
            no_loss
        } else {
            let all = all_by_deck(&bots, bot_ratings, target_rating);
            let all_no_loss = filter_candidates(&all, last_bot_id, last_deck.as_deref(), Some(&lost_decks), None);
            if !all_no_loss.is_empty() {
                all_no_loss
            } else {
                let rotated = filter_candidates(&all, last_bot_id, last_deck.as_deref(), None, None);
                if !rotated.is_empty() {
                    rotated
                } else {
                    let diff_bot: Vec<Candidate<'a>> = bots
                        .iter()
                        .copied()
                        .filter(|b| last_bot_id != Some(b.id.as_str()))
                        .map(|b| Candidate {
                            bot: b,
                            rating: bot_ratings.get(&b.id).copied().unwrap_or_else(|| b.start_rating()),
                        })
                        .collect();
                    if !diff_bot.is_empty() {
                        diff_bot
                    } else {
                        window
                    }
                }
            }
        }
    };

    if pool.len() == 1 {
        return Some(pool[0].bot);
    }

    let mut weights = Vec::with_capacity(pool.len());
    let mut total = 0.0;
    for c in &pool {
        let diff = c.rating.rating - target_rating;
        let w_rating = (-(diff * diff) / (2.0 * RATING_SIGMA * RATING_SIGMA)).exp().max(0.05);
        let arch = c.bot.effective_archetype();
        let w_arch = if last_lost_arch.as_deref().is_some_and(|a| !a.is_empty() && a == arch) {
            if loss_streak >= 2 {
                0.15
            } else {
                0.25
            }
        } else if recent_archs.contains(&arch) {
            0.5
        } else {
            1.0
        };
        let colors = c.bot.colors.as_deref().unwrap_or("");
        let w_color = if !colors.is_empty() && colors == last_colors { 0.6 } else { 1.0 };
        let w_fresh = if seen_15_decks.contains(c.bot.deck_key()) { 1.0 } else { 1.35 };
        let w = w_rating * w_arch * w_color * w_fresh;
        weights.push(w);
        total += w;
    }
    if total <= 0.0 {
        return Some(pool[random_index(pool.len())].bot);
    }
    let roll = random_unit() * total;
    let mut acc = 0.0;
    for (i, w) in weights.iter().enumerate() {
        acc += w;
        if roll <= acc {
            return Some(pool[i].bot);
        }
    }
    Some(pool[pool.len() - 1].bot)
}

/// Picks 3 distinct-deck Commander bots anchored on `primary`.
pub fn pick_pod<'a>(
    roster: &'a BotRoster,
    format: &str,
    queue: &str,
    primary: &'a LadderBot,
    player_rating: f64,
    rank_idx: i64,
    bot_ratings: &HashMap<String, GlickoRating>,
) -> Vec<&'a LadderBot> {
    let mut out = vec![primary];
    let mut used_decks = HashSet::new();
    if let Some(d) = primary.deck.as_deref().filter(|s| !s.is_empty()) {
        used_decks.insert(d.to_string());
    }
    let all = roster.bots_for(format, queue);
    let casual = format == "commander" && rank_idx <= 1;
    let mut pool: Vec<&LadderBot> = all
        .iter()
        .copied()
        .filter(|b| {
            if b.deck.as_deref().is_some_and(|d| used_decks.contains(d)) {
                return false;
            }
            !(casual && b.effective_tier() == "meta")
        })
        .collect();
    if pool.len() < 2 {
        pool = all.iter().copied().filter(|b| !b.deck.as_deref().is_some_and(|d| used_decks.contains(d))).collect();
    }
    pool.sort_by(|a, b| {
        let ra = bot_ratings.get(&a.id).copied().unwrap_or_else(|| a.start_rating()).rating;
        let rb = bot_ratings.get(&b.id).copied().unwrap_or_else(|| b.start_rating()).rating;
        (ra - player_rating).abs().total_cmp(&(rb - player_rating).abs())
    });
    let mut window: Vec<&LadderBot> = pool.into_iter().take(10).collect();
    shuffle(&mut window);
    for candidate in window {
        let ok = match candidate.deck.as_deref().filter(|s| !s.is_empty()) {
            Some(d) => used_decks.insert(d.to_string()),
            None => true,
        };
        if ok {
            out.push(candidate);
            if out.len() == 3 {
                break;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_ladder_roster_decks_resolve() {
        let ladder_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../data/ladder");
        let career_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../data/career");
        let roster = BotRoster::load(Some(ladder_dir), Some(career_dir));
        assert!(roster.is_loaded(), "expected bots.json to load");
        let mut missing = Vec::new();
        for bot in &roster.bots {
            if let Err(e) = roster.load_bot_deck(bot) {
                missing.push(format!("{}: {e}", bot.id));
            }
        }
        assert!(missing.is_empty(), "missing bot decks: {:?}", &missing[..missing.len().min(10)]);
    }
}
