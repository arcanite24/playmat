//! Stage 3C: Remaining Career (14), CareerProgress (11), and CareerModes (33) RPCs = 58 RPCs.
//! Persists Career decks, profiles, Gauntlet runs, Career Limited runs, and pets in SQLite (`db/career.db`),
//! uses `limited.rs` for booster packs & draft coaching, and pushes `GAME_EMOTE` via `SessionManager`.

use crate::career_content::{CareerData, ContentPackReport};
use crate::catalog::Catalog;
use crate::limited::{
    auto_build_limited_deck, bot_pick_index, generate_booster, score_draft_pick, LimitedCard, SeededRng,
};
use crate::lobby::{LobbyManager, SeatLaunch};
use crate::session::{base64_decode, base64_encode, base64url_encode, now_ms, SessionManager};
use playmat_protocol::handlers::Caller;
use playmat_protocol::jsonrpc::{Outcome, Request, INTERNAL_ERROR, INVALID_PARAMS, METHOD_NOT_FOUND, NOT_AUTHORIZED};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::sqlite::{SqliteConnectOptions, SqlitePool, SqlitePoolOptions};
use sqlx::Row;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};
use std::time::Duration;

pub const METHODS: &[&str] = &[
    // Career (14 remaining beyond career.rs)
    "careerState",
    "careerAcquirePrecon",
    "careerSetQuestPref",
    "careerDecks",
    "careerSaveNamedDeck",
    "careerSelectDeck",
    "careerDeleteDeck",
    "careerCommanderOpponents",
    "careerPlay",
    "careerCommanderPlay",
    "careerShop",
    "careerBuyPack",
    "careerExport",
    "careerImport",
    // CareerProgress (11 remaining beyond career.rs)
    "careerDaily",
    "careerWeekly",
    "careerMasteries",
    "careerHall",
    "careerPets",
    "careerProfileOf",
    "careerQuestTracker",
    "careerRedeemSwarmCredits",
    "careerSetPetStyle",
    "careerSetProgress",
    "gameEmote",
    // CareerModes (33)
    "careerCampaigns",
    "careerCampaignPlay",
    "careerCampaignDeck",
    "careerCampaignChoose",
    "careerPuzzles",
    "careerPuzzlePlay",
    "careerDailyPuzzle",
    "careerDailyPuzzlePlay",
    "careerPuzzleFilePlay",
    "careerMinedPuzzles",
    "careerMinedPuzzlePlay",
    "careerHordes",
    "careerHordePlay",
    "careerArchenemy",
    "careerArchenemyPlay",
    "careerThg",
    "careerThgPlay",
    "metaLibrary",
    "careerChallenge",
    "careerChallengePlay",
    "careerGauntlet",
    "careerGauntletStart",
    "careerGauntletMove",
    "careerGauntletPick",
    "careerGauntletPlay",
    "careerGauntletAbandon",
    "careerLimited",
    "careerLimitedStart",
    "careerLimitedPick",
    "careerLimitedCoach",
    "careerLimitedDeck",
    "careerLimitedPlay",
    "careerLimitedAbandon",
];

const SCHEMA: &[&str] = &[
    "CREATE TABLE IF NOT EXISTS `profile` (`user` TEXT PRIMARY KEY, `created` INTEGER NOT NULL, \
     `starter` TEXT NOT NULL DEFAULT '', `coins` INTEGER NOT NULL DEFAULT 0, `xp` INTEGER NOT NULL DEFAULT 0, \
     `wins` INTEGER NOT NULL DEFAULT 0, `losses` INTEGER NOT NULL DEFAULT 0, \
     `wc_common` INTEGER NOT NULL DEFAULT 0, `wc_uncommon` INTEGER NOT NULL DEFAULT 0, \
     `wc_rare` INTEGER NOT NULL DEFAULT 0, `wc_mythic` INTEGER NOT NULL DEFAULT 0, \
     `pack_tokens` INTEGER NOT NULL DEFAULT 0, `level_paid` INTEGER NOT NULL DEFAULT 1, \
     `quest_day` TEXT, `reroll_day` TEXT, `count_ai_games` INTEGER NOT NULL DEFAULT 0, \
     `show_progress` INTEGER NOT NULL DEFAULT 1, `quest_week` TEXT, \
     `capsule_tokens` INTEGER NOT NULL DEFAULT 0, `quest_pref` TEXT NOT NULL DEFAULT 'any')",
    "CREATE TABLE IF NOT EXISTS `progress_games` (`game_key` TEXT PRIMARY KEY, `user` TEXT NOT NULL, \
     `at` INTEGER NOT NULL, `details` TEXT, `kind` TEXT, `won` INTEGER, \
     `coins` INTEGER NOT NULL DEFAULT 0, `xp` INTEGER NOT NULL DEFAULT 0, \
     `reason` TEXT, `revoked` INTEGER NOT NULL DEFAULT 0)",
    "CREATE TABLE IF NOT EXISTS `career_named_decks` (`id` VARCHAR PRIMARY KEY, `player` VARCHAR COLLATE NOCASE, \
     `name` VARCHAR, `format` VARCHAR, `deck` TEXT, `active` INTEGER DEFAULT 0, `updatedAt` BIGINT)",
    "CREATE TABLE IF NOT EXISTS `career_decks` (`user` TEXT NOT NULL, `id` TEXT NOT NULL, `name` TEXT NOT NULL, \
     `deck` TEXT NOT NULL, `source` TEXT, `active` INTEGER NOT NULL DEFAULT 0, `updated` INTEGER NOT NULL, \
     `format` TEXT NOT NULL DEFAULT 'Constructed - Freeform', PRIMARY KEY (`user`, `id`))",
    "CREATE TABLE IF NOT EXISTS `career_pets` (`player` VARCHAR COLLATE NOCASE, `petId` VARCHAR, \
     `bond` INTEGER DEFAULT 0, `style` VARCHAR DEFAULT 'default', PRIMARY KEY(`player`, `petId`))",
    "CREATE TABLE IF NOT EXISTS `career_runs` (`player` VARCHAR COLLATE NOCASE, `mode` VARCHAR, \
     `state` TEXT, `updatedAt` BIGINT, PRIMARY KEY(`player`, `mode`))",
    "CREATE TABLE IF NOT EXISTS `weekly` (`user` TEXT NOT NULL, `week` TEXT NOT NULL, `wins` INTEGER NOT NULL DEFAULT 0, PRIMARY KEY (`user`, `week`))",
    "CREATE TABLE IF NOT EXISTS `daily` (`user` TEXT NOT NULL, `day` TEXT NOT NULL, `wins` INTEGER NOT NULL DEFAULT 0, `games` INTEGER NOT NULL DEFAULT 0, `person_games` INTEGER NOT NULL DEFAULT 0, PRIMARY KEY (`user`, `day`))",
    "CREATE TABLE IF NOT EXISTS `campaign_nodes` (`user` TEXT NOT NULL, `campaign` TEXT NOT NULL, `node` TEXT NOT NULL, `done_at` INTEGER NOT NULL, `choice` TEXT, PRIMARY KEY (`user`, `campaign`, `node`))",
    "CREATE TABLE IF NOT EXISTS `set_unlocks` (`user` TEXT NOT NULL, `set_code` TEXT NOT NULL, `at` INTEGER NOT NULL, PRIMARY KEY (`user`, `set_code`))",
    "CREATE TABLE IF NOT EXISTS `runs` (`id` TEXT PRIMARY KEY, `user` TEXT NOT NULL, `kind` TEXT NOT NULL, `started` INTEGER NOT NULL, `ended` INTEGER, `state` TEXT NOT NULL, `wins` INTEGER NOT NULL DEFAULT 0, `losses` INTEGER NOT NULL DEFAULT 0, `data` TEXT NOT NULL)",
    "CREATE TABLE IF NOT EXISTS `cards` (`user` TEXT NOT NULL, `set_code` TEXT NOT NULL, `card_number` TEXT NOT NULL, `name` TEXT NOT NULL, `rarity` TEXT NOT NULL, `count` INTEGER NOT NULL, PRIMARY KEY (`user`, `set_code`, `card_number`))",
    "CREATE TABLE IF NOT EXISTS `stats` (`user` TEXT NOT NULL, `counter` TEXT NOT NULL, `value` INTEGER NOT NULL, PRIMARY KEY (`user`, `counter`))",
    "CREATE TABLE IF NOT EXISTS `payouts` (`match_key` TEXT PRIMARY KEY, `user` TEXT NOT NULL, `at` INTEGER NOT NULL, `opponent` TEXT NOT NULL, `won` INTEGER NOT NULL, `coins` INTEGER NOT NULL, `xp` INTEGER NOT NULL, `note` TEXT)",
    "CREATE TABLE IF NOT EXISTS `puzzle_results` (`user` TEXT NOT NULL, `puzzle` TEXT NOT NULL, `attempts` INTEGER NOT NULL DEFAULT 0, `solved_at` INTEGER, `stars` INTEGER NOT NULL DEFAULT 0, PRIMARY KEY (`user`, `puzzle`))",
    "CREATE TABLE IF NOT EXISTS `challenge_results` (`user` TEXT NOT NULL, `week` TEXT NOT NULL, `attempts` INTEGER NOT NULL DEFAULT 0, `won` INTEGER NOT NULL DEFAULT 0, `best_turns` INTEGER, `best_life` INTEGER, `at` INTEGER NOT NULL, PRIMARY KEY (`user`, `week`))",
    "CREATE TABLE IF NOT EXISTS `quests` (`user` TEXT NOT NULL, `slot` INTEGER NOT NULL, `quest` TEXT NOT NULL, `progress` INTEGER NOT NULL DEFAULT 0, `assigned` TEXT NOT NULL, PRIMARY KEY (`user`, `slot`))",
    "CREATE TABLE IF NOT EXISTS `achievements` (`user` TEXT NOT NULL, `id` TEXT NOT NULL, `at` INTEGER NOT NULL, PRIMARY KEY (`user`, `id`))",
    "CREATE TABLE IF NOT EXISTS `unlocks` (`user` TEXT NOT NULL, `kind` TEXT NOT NULL, `item` TEXT NOT NULL, `at` INTEGER NOT NULL, PRIMARY KEY (`user`, `kind`, `item`))",
    "CREATE TABLE IF NOT EXISTS `card_styles` (`user` TEXT NOT NULL, `card` TEXT NOT NULL, `item` TEXT NOT NULL, PRIMARY KEY (`user`, `card`))",
    "CREATE TABLE IF NOT EXISTS `meta` (`key` TEXT PRIMARY KEY, `value` TEXT NOT NULL)",
    "CREATE TABLE IF NOT EXISTS `token_log` (`user` TEXT NOT NULL, `at` INTEGER NOT NULL, `amount` INTEGER NOT NULL, `reason` TEXT NOT NULL)",
];

const PROFILE_COLUMNS: &[(&str, &str)] = &[
    ("starter", "TEXT NOT NULL DEFAULT ''"),
    ("coins", "INTEGER NOT NULL DEFAULT 0"),
    ("xp", "INTEGER NOT NULL DEFAULT 0"),
    ("wins", "INTEGER NOT NULL DEFAULT 0"),
    ("losses", "INTEGER NOT NULL DEFAULT 0"),
    ("wc_common", "INTEGER NOT NULL DEFAULT 0"),
    ("wc_uncommon", "INTEGER NOT NULL DEFAULT 0"),
    ("wc_rare", "INTEGER NOT NULL DEFAULT 0"),
    ("wc_mythic", "INTEGER NOT NULL DEFAULT 0"),
    ("pack_tokens", "INTEGER NOT NULL DEFAULT 0"),
    ("level_paid", "INTEGER NOT NULL DEFAULT 1"),
    ("quest_day", "TEXT"),
    ("reroll_day", "TEXT"),
    ("count_ai_games", "INTEGER NOT NULL DEFAULT 0"),
    ("show_progress", "INTEGER NOT NULL DEFAULT 1"),
    ("quest_week", "TEXT"),
    ("capsule_tokens", "INTEGER NOT NULL DEFAULT 0"),
    ("quest_pref", "TEXT NOT NULL DEFAULT 'any'"),
];

const PROGRESS_GAME_COLUMNS: &[(&str, &str)] = &[
    ("details", "TEXT"),
    ("kind", "TEXT"),
    ("won", "INTEGER"),
    ("coins", "INTEGER NOT NULL DEFAULT 0"),
    ("xp", "INTEGER NOT NULL DEFAULT 0"),
    ("reason", "TEXT"),
    ("revoked", "INTEGER NOT NULL DEFAULT 0"),
];

const DEFAULT_RENOWN_XP: i64 = 5000;

/// Free Table Talk sticker IDs shipped in `career/cosmetics.json` and `Mage.Web.Client/src/app/match/emotes/emoteSets.ts`.
const FREE_EMOTE_PHRASES: &[&str] = &["hello", "good-game", "well-played", "thinking", "oops", "thanks"];

fn pet_style_required_tier(style: &str) -> Option<i64> {
    match style {
        "crown" | "shades" => Some(3),
        "wizard-hat" | "mana-collar" => Some(4),
        "astral-aura" => Some(5),
        _ => None,
    }
}

fn pet_tier_for_bond(xp: i64) -> i64 {
    let mut tier = 1;
    for (idx, req) in [100, 250, 600, 1200].iter().enumerate() {
        if xp >= *req {
            tier = (idx as i64) + 2;
        }
    }
    tier
}

fn is_commander_starter(s: &Value) -> bool {
    s.get("track").and_then(Value::as_str).is_some_and(|t| t.eq_ignore_ascii_case("commander"))
        || s.get("format").and_then(Value::as_str).is_some_and(|f| f.to_ascii_lowercase().contains("commander"))
        || s.get("cards").and_then(Value::as_i64).is_some_and(|c| c >= 100)
}

fn user_key(user: &str) -> String {
    user.to_lowercase()
}

const LIMITED_SEALED_ENTRY: i64 = 400;
const LIMITED_DRAFT_ENTRY: i64 = 250;
const LIMITED_LEAGUE_GAMES: u32 = 5;
const PUZZLE_FIRST_SOLVE_COINS: i64 = 15;
const PUZZLE_FIRST_SOLVE_XP: i64 = 50;
const DAILY_PUZZLE_COINS: i64 = 20;
const DAILY_PUZZLE_XP: i64 = 40;
const CHALLENGE_FIRST_WIN_COINS: i64 = 50;
const CHALLENGE_FIRST_WIN_XP: i64 = 100;
const ARCHENEMY_FIRST_WIN_COINS: i64 = 80;
const ARCHENEMY_FIRST_WIN_XP: i64 = 100;
const THG_FIRST_WIN_COINS: i64 = 75;
const THG_FIRST_WIN_XP: i64 = 90;
const HORDE_FIRST_WIN_COINS: i64 = 60;
const HORDE_FIRST_WIN_XP: i64 = 80;

const POINT_RANKS: &[&str] = &["Novice", "Apprentice", "Adept", "Expert", "Master", "Grandmaster", "Legend"];
const POINT_RANK_STARTS: &[i64] = &[0, 100, 300, 750, 1500, 3000, 5000];
const MASTERY_FORMATS: &[&str] =
    &["standard", "pioneer", "modern", "legacy", "vintage", "pauper", "commander", "brawl", "limited"];
const MASTERY_MODES: &[&str] = &["gauntlet", "horde", "archenemy", "thg"];

fn point_rank(points: i64) -> usize {
    let mut rank = 0;
    while rank + 1 < POINT_RANK_STARTS.len() && points >= POINT_RANK_STARTS[rank + 1] {
        rank += 1;
    }
    rank
}

fn limited_entry(kind: &str) -> i64 {
    if kind.eq_ignore_ascii_case("sealed") {
        LIMITED_SEALED_ENTRY
    } else {
        LIMITED_DRAFT_ENTRY
    }
}

fn limited_max_wins(shape: &str) -> u32 {
    match shape {
        "arena" => 7,
        "league" => 0,
        _ => 3,
    }
}

fn limited_max_losses(shape: &str) -> u32 {
    match shape {
        "arena" => 3,
        "league" => 0,
        _ => 2,
    }
}

fn limited_max_games(shape: &str) -> u32 {
    if shape == "league" {
        LIMITED_LEAGUE_GAMES
    } else {
        0
    }
}

fn limited_rewards_table(kind: &str, shape: &str) -> &'static [i64] {
    let sealed = kind.eq_ignore_ascii_case("sealed");
    match (shape, sealed) {
        ("arena", true) => &[40, 80, 140, 220, 300, 400, 500, 650],
        ("arena", false) => &[20, 60, 110, 170, 240, 320, 420, 560],
        ("league", true) => &[30, 80, 150, 240, 350, 500],
        ("league", false) => &[20, 60, 110, 180, 270, 400],
        (_, true) => &[30, 100, 200, 400],
        (_, false) => &[20, 75, 160, 300],
    }
}

fn limited_reward(kind: &str, shape: &str, wins: u32) -> i64 {
    let table = limited_rewards_table(kind, shape);
    table[(wins as usize).min(table.len() - 1)]
}

fn limited_shapes_json() -> Value {
    json!([
        {
            "id": "classic",
            "name": "Classic",
            "text": "Play until three wins or two losses.",
            "wins": 3,
            "losses": 2,
            "games": 0,
            "sealedRewards": limited_rewards_table("sealed", "classic"),
            "draftRewards": limited_rewards_table("draft", "classic"),
        },
        {
            "id": "arena",
            "name": "Arena",
            "text": "Play until seven wins or three losses. A longer road and a bigger top prize.",
            "wins": 7,
            "losses": 3,
            "games": 0,
            "sealedRewards": limited_rewards_table("sealed", "arena"),
            "draftRewards": limited_rewards_table("draft", "arena"),
        },
        {
            "id": "league",
            "name": "League",
            "text": "Five matches, win or lose. After each one a fresh pack joins your pool, so rebuild as it grows.",
            "wins": 0,
            "losses": 0,
            "games": LIMITED_LEAGUE_GAMES,
            "sealedRewards": limited_rewards_table("sealed", "league"),
            "draftRewards": limited_rewards_table("draft", "league"),
        },
    ])
}

fn limited_colors_str(mask: u8) -> String {
    let mut s = String::new();
    for (bit, ch) in [(1u8, 'W'), (2, 'U'), (4, 'B'), (8, 'R'), (16, 'G')] {
        if mask & bit != 0 {
            s.push(ch);
        }
    }
    s
}

fn limited_card_json(c: &LimitedCard) -> Value {
    json!({
        "name": c.name,
        "setCode": c.set_code,
        "cardNumber": c.card_number,
        "rarity": c.rarity,
        "colors": limited_colors_str(c.colors),
        "creature": c.is_creature,
        "land": c.is_land,
        "manaValue": c.mana_value,
    })
}

fn limited_deck_info_list(cards: &[LimitedCard]) -> Value {
    let mut counts: std::collections::BTreeMap<(String, String, String), i64> = std::collections::BTreeMap::new();
    for c in cards {
        *counts.entry((c.name.clone(), c.set_code.clone(), c.card_number.clone())).or_insert(0) += 1;
    }
    Value::Array(
        counts
            .into_iter()
            .map(|((name, sc, cn), amount)| {
                json!({
                    "cardName": name,
                    "setCode": sc,
                    "cardNumber": cn,
                    "amount": amount,
                })
            })
            .collect(),
    )
}

fn limited_deck_as_wire(deck: &Value, set_code: &str) -> Value {
    if deck.is_array() {
        json!({"name": format!("{set_code} Limited"), "cards": deck, "sideboard": []})
    } else if deck.is_object() {
        deck.clone()
    } else {
        json!({"name": format!("{set_code} Limited"), "cards": [], "sideboard": []})
    }
}

fn validate_limited_deck(run: &LimitedRunData, deck: &Value) -> Result<(), Outcome> {
    if run.phase.eq_ignore_ascii_case("draft") {
        return Err(Outcome::error(INVALID_PARAMS, "Finish drafting before building or playing your deck."));
    }
    let items: &[Value] = if let Some(arr) = deck.as_array() {
        arr
    } else if let Some(arr) = deck.get("cards").and_then(Value::as_array) {
        arr
    } else {
        return Err(Outcome::error(INVALID_PARAMS, "Limited deck must have at least 40 cards."));
    };
    let mut pool_counts: HashMap<String, i64> = HashMap::new();
    for card in &run.pool {
        *pool_counts.entry(card.name.to_lowercase()).or_default() += 1;
    }
    let mut used: HashMap<String, (String, i64)> = HashMap::new();
    let mut total: i64 = 0;
    for entry in items {
        let (name, amount) = if let Some(s) = entry.as_str() {
            (s.trim(), 1i64)
        } else if let Some(obj) = entry.as_object() {
            let Some(n) = obj
                .get("cardName")
                .or_else(|| obj.get("name"))
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
            else {
                continue;
            };
            let amt = obj.get("amount").or_else(|| obj.get("count")).and_then(Value::as_i64).unwrap_or(1);
            (n, amt)
        } else {
            continue;
        };
        if name.is_empty() {
            continue;
        }
        if amount <= 0 {
            return Err(Outcome::error(INVALID_PARAMS, "Card amount must be positive."));
        }
        total = total.saturating_add(amount);
        if crate::career::BASIC_NAMES.iter().any(|b| b.eq_ignore_ascii_case(name)) {
            continue;
        }
        let slot = used.entry(name.to_lowercase()).or_insert_with(|| (name.to_string(), 0));
        slot.1 = slot.1.saturating_add(amount);
    }
    if total < 40 {
        return Err(Outcome::error(INVALID_PARAMS, format!("Limited deck must have at least 40 cards (got {total}).")));
    }
    for (name_lc, (display_name, want)) in used {
        let have = pool_counts.get(&name_lc).copied().unwrap_or(0);
        if want > have {
            return Err(Outcome::error(
                INVALID_PARAMS,
                format!("Card {display_name} exceeds drafted pool count ({have}/{want})."),
            ));
        }
    }
    Ok(())
}

fn limited_deck_as_array(deck: &Value) -> Value {
    if deck.is_array() {
        deck.clone()
    } else if let Some(arr) = deck.get("cards").and_then(Value::as_array) {
        Value::Array(
            arr.iter()
                .map(|c| if let Some(name) = c.as_str() { json!({"cardName": name, "amount": 1}) } else { c.clone() })
                .collect(),
        )
    } else {
        json!([])
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct LimitedRunData {
    kind: String,
    shape: String,
    set_code: String,
    set_name: String,
    phase: String,
    round: usize,
    pick: usize,
    #[serde(default)]
    current_pack: Vec<LimitedCard>,
    #[serde(default)]
    unopened: Vec<Vec<LimitedCard>>,
    #[serde(default)]
    pool: Vec<LimitedCard>,
    #[serde(default)]
    added: Vec<LimitedCard>,
    #[serde(default)]
    deck: Value,
    #[serde(default)]
    cards_kept: bool,
    #[serde(default)]
    cube: bool,
}

impl LimitedRunData {
    fn to_json(&self, id: &str, state: &str, wins: u32, losses: u32, include_lists: bool) -> Value {
        let shape = if self.shape.is_empty() { "classic" } else { self.shape.as_str() };
        let mut obj = json!({
            "id": id,
            "kind": self.kind,
            "shape": shape,
            "setCode": self.set_code,
            "setName": if self.set_name.is_empty() { &self.set_code } else { &self.set_name },
            "state": state,
            "phase": self.phase,
            "round": self.round,
            "pick": self.pick,
            "packNum": self.round,
            "pickNum": self.pick,
            "wins": wins,
            "losses": losses,
            "maxWins": limited_max_wins(shape),
            "maxLosses": limited_max_losses(shape),
            "maxGames": limited_max_games(shape),
            "nextReward": limited_reward(&self.kind, shape, wins + 1),
        });
        if include_lists {
            obj["pack"] = Value::Array(self.current_pack.iter().map(limited_card_json).collect());
            obj["pool"] = Value::Array(self.pool.iter().map(limited_card_json).collect());
            obj["added"] = Value::Array(self.added.iter().map(limited_card_json).collect());
            obj["deck"] = limited_deck_as_array(&self.deck);
        }
        obj
    }
}

fn sign_career_export(body: &str, secret: &str) -> String {
    let key = ring::hmac::Key::new(ring::hmac::HMAC_SHA256, secret.as_bytes());
    let sig = ring::hmac::sign(&key, body.as_bytes());
    base64url_encode(sig.as_ref())
}

fn ct_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

pub struct CareerModesManager {
    pool: SqlitePool,
    solo_pool: RwLock<Option<SqlitePool>>,
    sessions: Arc<SessionManager>,
    lobby: RwLock<Option<Arc<LobbyManager>>>,
    content_dir: Option<PathBuf>,
    packs_dir: RwLock<Option<PathBuf>>,
    content: RwLock<Arc<CareerData>>,
}

impl CareerModesManager {
    pub async fn open(db_path: Option<&Path>, sessions: Arc<SessionManager>) -> anyhow::Result<Arc<Self>> {
        let opts = match db_path {
            Some(p) => {
                if let Some(dir) = p.parent().filter(|d| !d.as_os_str().is_empty()) {
                    std::fs::create_dir_all(dir)?;
                }
                SqliteConnectOptions::new().filename(p).create_if_missing(true).busy_timeout(Duration::from_secs(10))
            }
            None => SqliteConnectOptions::new().in_memory(true).shared_cache(false),
        };
        let max_conn = if db_path.is_some() { 2 } else { 1 };
        let pool = SqlitePoolOptions::new().max_connections(max_conn).connect_with(opts).await?;
        for s in SCHEMA {
            sqlx::query(s).execute(&pool).await?;
        }
        ensure_columns(&pool, "profile", PROFILE_COLUMNS).await?;
        ensure_columns(&pool, "progress_games", PROGRESS_GAME_COLUMNS).await?;
        migrate_legacy_career_profile(&pool).await?;
        let _ = sqlx::query(
            "INSERT OR IGNORE INTO `career_decks` (`user`, `id`, `name`, `deck`, `source`, `active`, `updated`, `format`) \
             SELECT LOWER(`player`), `id`, `name`, `deck`, NULL, `active`, COALESCE(`updatedAt`, 0), \
             COALESCE(`format`, 'Constructed - Freeform') FROM `career_named_decks`",
        )
        .execute(&pool)
        .await;
        let content_dir = crate::career_content::resolve_career_dir();
        let data = CareerData::load(content_dir.as_deref(), None);
        Ok(Arc::new(Self {
            pool,
            solo_pool: RwLock::new(None),
            sessions,
            lobby: RwLock::new(None),
            content_dir,
            packs_dir: RwLock::new(None),
            content: RwLock::new(Arc::new(data)),
        }))
    }

    pub fn set_solo_pool(&self, pool: SqlitePool) {
        *self.solo_pool.write().unwrap() = Some(pool);
    }

    fn solo_pool(&self) -> Option<SqlitePool> {
        self.solo_pool.read().unwrap().clone()
    }

    pub fn set_packs_dir(&self, dir: PathBuf) {
        *self.packs_dir.write().unwrap() = Some(dir);
        self.reload_content();
    }

    pub fn content(&self) -> Arc<CareerData> {
        self.content.read().unwrap().clone()
    }

    /// Reloads Career JSON/deck assets and uploaded content packs live.
    pub fn reload_content(&self) -> Vec<ContentPackReport> {
        let dir = self.content_dir.clone().or_else(crate::career_content::resolve_career_dir);
        let packs = self.packs_dir.read().unwrap().clone();
        let loaded = CareerData::load(dir.as_deref(), packs.as_deref());
        let reports = loaded.pack_reports.clone();
        *self.content.write().unwrap() = Arc::new(loaded);
        reports
    }

    pub fn set_lobby(&self, lobby: Arc<LobbyManager>) {
        *self.lobby.write().unwrap() = Some(lobby);
    }

    pub fn with_lobby(self: Arc<Self>, lobby: Arc<LobbyManager>) -> Arc<Self> {
        self.set_lobby(lobby);
        self
    }

    pub fn pool(&self) -> &SqlitePool {
        &self.pool
    }

    pub async fn in_memory(sessions: Arc<SessionManager>) -> anyhow::Result<Arc<Self>> {
        Self::open(None, sessions).await
    }

    pub fn handles(&self, method: &str) -> bool {
        METHODS.contains(&method)
    }

    pub async fn call(&self, caller: &Caller, request: &Request, catalog: Option<&Catalog>) -> Outcome {
        let p = &request.params;
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        if request.method != "gameEmote"
            && (self.sessions.config.career_env_off
                || self.sessions.setting_value("career").await.is_some_and(|v| v.eq_ignore_ascii_case("off")))
        {
            return Outcome::error(INVALID_PARAMS, "Career mode is disabled on this server.");
        }
        match request.method.as_str() {
            // --- Career (14) ---
            "careerState" => self.rpc_career_state(user).await,
            "careerAcquirePrecon" => self.rpc_career_acquire_precon(user, p, catalog).await,
            "careerSetQuestPref" => {
                let pref = p.first().and_then(Value::as_str).unwrap_or("any").trim();
                self.ensure_profile(user).await;
                let _ = sqlx::query("UPDATE `profile` SET `quest_pref` = ? WHERE `user` = ?")
                    .bind(pref)
                    .bind(user_key(user))
                    .execute(&self.pool)
                    .await;
                Outcome::Result(Value::String(pref.to_string()))
            }
            "careerDecks" => self.rpc_career_decks(user).await,
            "careerSaveNamedDeck" => self.rpc_career_save_named_deck(user, p).await,
            "careerSelectDeck" => self.rpc_career_select_deck(user, p).await,
            "careerDeleteDeck" => self.rpc_career_delete_deck(user, p).await,
            "careerCommanderOpponents" => self.rpc_career_commander_opponents(user).await,
            "careerPlay" => self.rpc_career_play(user, p).await,
            "careerCommanderPlay" => self.rpc_career_commander_play(user, p).await,
            "careerShop" => self.rpc_career_shop(user, catalog).await,
            "careerBuyPack" => self.rpc_career_buy_pack(user, p, catalog).await,
            "careerExport" => self.rpc_career_export(user).await,
            "careerImport" => self.rpc_career_import(user, p).await,

            // --- CareerProgress (11) ---
            "careerDaily" => self.rpc_career_daily(user).await,
            "careerWeekly" => self.rpc_career_weekly(user).await,
            "careerMasteries" => self.rpc_career_masteries(user, p).await,
            "careerHall" => self.rpc_career_hall(user).await,
            "careerPets" => self.rpc_career_pets(user).await,
            "careerSetPetStyle" => self.rpc_career_set_pet_style(user, p).await,
            "careerProfileOf" => self.rpc_career_profile_of(p).await,
            "careerQuestTracker" => self.rpc_career_quest_tracker(user, p).await,
            "careerRedeemSwarmCredits" => self.rpc_career_redeem_swarm_credits(user, p).await,
            "careerSetProgress" => self.rpc_career_set_progress(user, catalog).await,
            "gameEmote" => self.rpc_game_emote(user, p).await,

            // --- CareerModes (33) ---
            "careerCampaigns" => self.rpc_career_campaigns(user).await,
            "careerCampaignDeck" => {
                let data = self.content();
                let cid = p.first().and_then(Value::as_str).unwrap_or("");
                let chapter_or_node = p.get(1).and_then(Value::as_str).unwrap_or("");
                let deck = data
                    .find_campaign_node(cid, chapter_or_node)
                    .and_then(|(_, ch, node)| {
                        node.get("deck")
                            .and_then(Value::as_str)
                            .or_else(|| node.get("playerDeck").and_then(Value::as_str))
                            .or_else(|| ch.get("deck").and_then(Value::as_str))
                    })
                    .or_else(|| {
                        data.find_campaign(cid)
                            .and_then(|c| c.get("chapters").and_then(Value::as_array))
                            .and_then(|chapters| {
                                chapters
                                    .iter()
                                    .find(|ch| ch.get("id").and_then(Value::as_str) == Some(chapter_or_node))
                                    .or_else(|| chapters.first())
                            })
                            .and_then(|ch| ch.get("deck").and_then(Value::as_str))
                    })
                    .and_then(|file| data.resolve_deck(file))
                    .unwrap_or_else(|| json!({"name": "Campaign Deck", "cards": [], "sideboard": []}));
                Outcome::Result(deck)
            }
            "careerCampaignChoose" => self.rpc_career_campaign_choose(user, p).await,
            "careerPuzzles" => self.rpc_career_puzzles(user).await,
            "careerDailyPuzzle" => self.rpc_career_daily_puzzle(user).await,
            "careerMinedPuzzles" => self.rpc_career_mined_puzzles(user).await,
            "careerHordes" => self.rpc_career_hordes(user).await,
            "careerArchenemy" => self.rpc_career_archenemy(user).await,
            "careerThg" => self.rpc_career_thg(user).await,
            "metaLibrary" => {
                let data = self.content();
                Outcome::Result(Value::Array(data.meta_library.clone()))
            }
            "careerChallenge" => self.rpc_career_challenge(user).await,
            "careerCampaignPlay" => self.rpc_campaign_play(user, p).await,
            "careerPuzzlePlay" => self.rpc_puzzle_play(user, p).await,
            "careerDailyPuzzlePlay" => self.rpc_daily_puzzle_play(user).await,
            "careerPuzzleFilePlay" => self.rpc_puzzle_file_play(user, p).await,
            "careerMinedPuzzlePlay" => self.rpc_mined_puzzle_play(user, p).await,
            "careerHordePlay" => self.rpc_horde_play(user, p).await,
            "careerArchenemyPlay" => self.rpc_archenemy_play(user, p).await,
            "careerThgPlay" => self.rpc_thg_play(user, p).await,
            "careerChallengePlay" => self.rpc_challenge_play(user, p).await,

            // Gauntlet (6)
            "careerGauntlet" => {
                let key = user_key(user);
                self.ensure_profile(user).await;
                let data = self.content();
                Outcome::Result(crate::gauntlet::state(&self.pool, &data, &key).await)
            }
            "careerGauntletStart" => {
                let key = user_key(user);
                self.ensure_profile(user).await;
                let data = self.content();
                match crate::gauntlet::start(&self.pool, &data, catalog, &key, p.first(), now_ms()).await {
                    Ok(run) => Outcome::Result(run),
                    Err(msg) => Outcome::error(INVALID_PARAMS, msg),
                }
            }
            "careerGauntletMove" => {
                let key = user_key(user);
                self.ensure_profile(user).await;
                let data = self.content();
                let node_id = p.first().and_then(Value::as_str).unwrap_or("");
                match crate::gauntlet::move_to(&self.pool, &data, &key, node_id).await {
                    Ok(run) => Outcome::Result(run),
                    Err(msg) => Outcome::error(INVALID_PARAMS, msg),
                }
            }
            "careerGauntletPick" => {
                let key = user_key(user);
                self.ensure_profile(user).await;
                let data = self.content();
                let ids: Vec<String> = p
                    .first()
                    .and_then(Value::as_array)
                    .map(|arr| arr.iter().filter_map(Value::as_str).map(str::to_string).collect())
                    .unwrap_or_default();
                match crate::gauntlet::pick(&self.pool, &data, catalog, &key, &ids).await {
                    Ok(run) => Outcome::Result(run),
                    Err(msg) => Outcome::error(INVALID_PARAMS, msg),
                }
            }
            "careerGauntletPlay" => self.rpc_gauntlet_play(user).await,
            "careerGauntletAbandon" => {
                let key = user_key(user);
                self.ensure_profile(user).await;
                let data = self.content();
                match crate::gauntlet::abandon(&self.pool, &data, &key, now_ms()).await {
                    Ok(run) => Outcome::Result(run),
                    Err(msg) => Outcome::error(INVALID_PARAMS, msg),
                }
            }

            // Career Limited (7)
            "careerLimited" => self.rpc_limited_state(user).await,
            "careerLimitedStart" => self.rpc_limited_start(user, p, catalog).await,
            "careerLimitedPick" => self.rpc_limited_pick(user, p).await,
            "careerLimitedCoach" => self.rpc_limited_coach(user).await,
            "careerLimitedDeck" => self.rpc_limited_deck(user, p).await,
            "careerLimitedPlay" => self.rpc_limited_play(user, catalog).await,
            "careerLimitedAbandon" => self.rpc_limited_abandon(user).await,

            _ => Outcome::error(METHOD_NOT_FOUND, "Unknown career method"),
        }
    }

    async fn ensure_profile(&self, user: &str) {
        let _ =
            sqlx::query("INSERT OR IGNORE INTO `profile` (`user`, `created`, `starter`, `coins`) VALUES (?, ?, '', 0)")
                .bind(user_key(user))
                .bind(now_ms())
                .execute(&self.pool)
                .await;
    }

    /// Idempotently records a standalone match payout in `progress_games` and credits `profile`.
    pub async fn record_match_payout(
        &self,
        user: &str,
        game_key: &str,
        kind: &str,
        won: bool,
        turns: u32,
        reason: &str,
    ) -> bool {
        let key = user_key(user);
        self.ensure_profile(user).await;
        let now = now_ms();
        let (coins, xp) = if turns < 3 {
            (0i64, 0i64)
        } else if won {
            (25i64, 50i64)
        } else {
            (5i64, 20i64)
        };
        let xp_before: i64 = sqlx::query_scalar("SELECT `xp` FROM `profile` WHERE `user` = ?")
            .bind(&key)
            .fetch_optional(&self.pool)
            .await
            .ok()
            .flatten()
            .unwrap_or(0);
        let (level_before, _, _) = crate::career::xp_into_level(xp_before);
        let (level_after, xp_into_level, xp_for_next) = crate::career::xp_into_level(xp_before + xp);
        let note = if turns < 3 { Some("The game ended before turn 3, so it paid nothing.") } else { None };
        let details = json!({
            "gameKey": game_key,
            "kind": kind,
            "xpBefore": xp_before,
            "career": kind == "career",
            "won": won,
            "coins": coins,
            "xp": xp,
            "note": note,
            "levelBefore": level_before,
            "levelAfter": level_after,
            "xpIntoLevel": xp_into_level,
            "xpForNext": xp_for_next,
        })
        .to_string();
        let inserted = sqlx::query(
            "INSERT OR IGNORE INTO `progress_games` (`game_key`, `user`, `at`, `details`, `kind`, `won`, `coins`, `xp`, `reason`, `revoked`) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, 0)",
        )
        .bind(game_key)
        .bind(&key)
        .bind(now)
        .bind(&details)
        .bind(kind)
        .bind(i64::from(won))
        .bind(coins)
        .bind(xp)
        .bind(reason)
        .execute(&self.pool)
        .await
        .map(|r| r.rows_affected() == 1)
        .unwrap_or(false);
        if !inserted {
            return false;
        }
        let _ = sqlx::query(
            "UPDATE `profile` SET `coins` = `coins` + ?, `xp` = `xp` + ?, `wins` = `wins` + ?, `losses` = `losses` + ? \
             WHERE `user` = ?",
        )
        .bind(coins)
        .bind(xp)
        .bind(i64::from(won))
        .bind(i64::from(!won))
        .bind(&key)
        .execute(&self.pool)
        .await;
        true
    }

    async fn profile_json(&self, user: &str) -> (String, Value) {
        let key = user_key(user);
        let row = sqlx::query(
            "SELECT `created`, `starter`, `coins`, `xp`, `wins`, `losses`, `wc_common`, `wc_uncommon`, \
             `wc_rare`, `wc_mythic`, `pack_tokens`, `capsule_tokens`, `show_progress`, `quest_pref` \
             FROM `profile` WHERE `user` = ?",
        )
        .bind(&key)
        .fetch_optional(&self.pool)
        .await
        .ok()
        .flatten();
        let active_deck: Option<String> = sqlx::query_scalar(
            "SELECT `id` FROM `career_decks` WHERE `user` = ? AND `active` = 1 ORDER BY `updated` DESC LIMIT 1",
        )
        .bind(&key)
        .fetch_optional(&self.pool)
        .await
        .ok()
        .flatten();
        let cards_count: i64 = sqlx::query_scalar("SELECT COALESCE(SUM(`count`), 0) FROM `cards` WHERE `user` = ?")
            .bind(&key)
            .fetch_optional(&self.pool)
            .await
            .ok()
            .flatten()
            .unwrap_or(0);
        let (
            created,
            starter,
            coins,
            xp,
            wins,
            losses,
            wc_common,
            wc_uncommon,
            wc_rare,
            wc_mythic,
            pack_tokens,
            capsule_tokens,
            show,
            qpref,
        ) = match row {
            Some(r) => (
                r.try_get::<i64, _>(0).unwrap_or(0),
                r.try_get::<String, _>(1).unwrap_or_default(),
                r.try_get::<i64, _>(2).unwrap_or(0),
                r.try_get::<i64, _>(3).unwrap_or(0),
                r.try_get::<i64, _>(4).unwrap_or(0),
                r.try_get::<i64, _>(5).unwrap_or(0),
                r.try_get::<i64, _>(6).unwrap_or(0),
                r.try_get::<i64, _>(7).unwrap_or(0),
                r.try_get::<i64, _>(8).unwrap_or(0),
                r.try_get::<i64, _>(9).unwrap_or(0),
                r.try_get::<i64, _>(10).unwrap_or(0),
                r.try_get::<i64, _>(11).unwrap_or(0),
                r.try_get::<i64, _>(12).unwrap_or(1) != 0,
                r.try_get::<Option<String>, _>(13).ok().flatten().unwrap_or_else(|| "any".into()),
            ),
            None => (0, String::new(), 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, true, "any".into()),
        };
        let (level, _, _) = crate::career::xp_into_level(xp);
        let renown = crate::career::renown_for(xp, DEFAULT_RENOWN_XP);
        let prof = json!({
            "player": user,
            "created": created,
            "starter": starter,
            "coins": coins,
            "xp": xp,
            "level": level,
            "wins": wins,
            "losses": losses,
            "wildcards": {
                "common": wc_common,
                "uncommon": wc_uncommon,
                "rare": wc_rare,
                "mythic": wc_mythic,
            },
            "cards": cards_count,
            "packTokens": pack_tokens,
            "capsuleTokens": capsule_tokens,
            "renown": renown,
            "countAiGames": true,
            "collection": !starter.is_empty(),
            "questPref": qpref,
            "showProgress": show,
            "activeDeckId": active_deck,
        });
        (qpref, prof)
    }

    async fn rpc_career_state(&self, user: &str) -> Outcome {
        self.ensure_profile(user).await;
        let (qpref, prof) = self.profile_json(user).await;
        Outcome::Result(json!({
            "enabled": true,
            "started": true,
            "questPref": qpref,
            "profile": prof,
        }))
    }

    async fn rpc_career_commander_opponents(&self, user: &str) -> Outcome {
        let key = user_key(user);
        let data = self.content();
        if data.commander_opponents.is_empty() {
            return Outcome::Result(json!([{
                "id": "cmd-1",
                "name": "Archmage Talrand",
                "tier": 1,
                "colors": "U",
                "format": "commander",
                "unlocked": true,
                "wins": 0,
                "winCoins": crate::career_content::win_coins(1),
                "pips": 1,
            }]));
        }
        let rows = sqlx::query("SELECT opponent, COUNT(*) FROM payouts WHERE user = ? AND won = 1 GROUP BY opponent")
            .bind(&key)
            .fetch_all(&self.pool)
            .await
            .unwrap_or_default();
        let mut wins_map: HashMap<String, i64> = HashMap::new();
        for r in rows {
            let oid: String = r.try_get(0).unwrap_or_default();
            let cnt: i64 = r.try_get(1).unwrap_or(0);
            wins_map.insert(oid, cnt);
        }
        let mut wins_by_tier: HashMap<i64, i64> = HashMap::new();
        for o in &data.commander_opponents {
            let tier = o.get("tier").and_then(Value::as_i64).unwrap_or(1);
            let oid = o.get("id").and_then(Value::as_str).unwrap_or("");
            *wins_by_tier.entry(tier).or_default() += wins_map.get(oid).copied().unwrap_or(0);
        }
        let mut sorted: Vec<&Value> = data.commander_opponents.iter().collect();
        sorted.sort_by(|a, b| {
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
        let list: Vec<Value> = sorted
            .into_iter()
            .map(|o| {
                let mut obj = o.clone();
                let oid = o.get("id").and_then(Value::as_str).unwrap_or("");
                let tier = o.get("tier").and_then(Value::as_i64).unwrap_or(1);
                let tinfo = data.commander_tier_info(tier);
                let w = wins_map.get(oid).copied().unwrap_or(0);
                let tier_open = tier == 1
                    || wins_by_tier.get(&(tier - 1)).copied().unwrap_or(0) >= crate::career::WINS_TO_UNLOCK_NEXT_TIER;
                let style = crate::career_content::opponent_style(o);
                let lists = o.get("decks").and_then(Value::as_array).map(|a| a.len()).unwrap_or(1);
                let ai_type = o
                    .get("aiType")
                    .and_then(Value::as_str)
                    .or_else(|| tinfo.and_then(|t| t.get("aiType").and_then(Value::as_str)))
                    .unwrap_or("mad");
                if let Some(m) = obj.as_object_mut() {
                    m.insert("format".into(), json!("commander"));
                    m.insert("wins".into(), json!(w));
                    m.insert("unlocked".into(), json!(tier_open));
                    m.insert("winCoins".into(), json!(crate::career_content::win_coins(tier)));
                    m.insert("pips".into(), json!(crate::career_content::opponent_pips(o, tier)));
                    m.insert("lists".into(), json!(lists));
                    m.insert("aiType".into(), json!(ai_type));
                    if let Some(skill) = o
                        .get("skill")
                        .and_then(Value::as_i64)
                        .or_else(|| tinfo.and_then(|t| t.get("skill").and_then(Value::as_i64)))
                    {
                        m.entry("skill".to_string()).or_insert_with(|| json!(skill));
                    }
                    if let Some(tname) = tinfo.and_then(|t| t.get("name").and_then(Value::as_str)) {
                        m.entry("tierName".to_string()).or_insert_with(|| json!(tname));
                    }
                    if !style.is_empty() {
                        m.insert("style".into(), json!(style));
                    }
                }
                obj
            })
            .collect();
        Outcome::Result(Value::Array(list))
    }

    async fn rpc_career_acquire_precon(&self, user: &str, params: &[Value], catalog: Option<&Catalog>) -> Outcome {
        const PRECON_PRICE: i64 = 800;
        const PLAYSET: i64 = 4;
        const MAX_SAVED_DECKS: i64 = 40;
        self.ensure_profile(user).await;
        self.ensure_starter_deck_row(user).await;
        let key = user_key(user);
        let starter_id = params.first().and_then(Value::as_str).unwrap_or("").trim();
        let data = self.content();
        let Some(starter) = data.starters.iter().find(|s| s.get("id").and_then(Value::as_str) == Some(starter_id))
        else {
            return Outcome::error(INVALID_PARAMS, format!("There is no Commander precon {starter_id}."));
        };
        let is_commander_starter = |s: &Value| {
            s.get("track").and_then(Value::as_str).is_some_and(|t| t.eq_ignore_ascii_case("commander"))
                || s.get("format").and_then(Value::as_str).is_some_and(|f| f.to_ascii_lowercase().contains("commander"))
                || s.get("cards").and_then(Value::as_i64).is_some_and(|c| c >= 100)
        };
        if !is_commander_starter(starter) {
            return Outcome::error(INVALID_PARAMS, format!("There is no Commander precon {starter_id}."));
        }
        let starter_name = starter.get("name").and_then(Value::as_str).unwrap_or(starter_id).to_string();
        let deck_file = starter
            .get("deck")
            .and_then(Value::as_str)
            .or_else(|| starter.get("file").and_then(Value::as_str))
            .unwrap_or("");
        let deck = data
            .resolve_deck(&format!("starters/{deck_file}"))
            .or_else(|| data.resolve_deck(deck_file))
            .unwrap_or_else(|| json!({"name": starter_name, "cards": [], "sideboard": []}));
        let profile_row = sqlx::query("SELECT `starter`, `coins` FROM `profile` WHERE `user` = ?")
            .bind(&key)
            .fetch_optional(&self.pool)
            .await
            .ok()
            .flatten();
        let (current_starter, coins) = match profile_row {
            Some(r) => (r.try_get::<String, _>(0).unwrap_or_default(), r.try_get::<i64, _>(1).unwrap_or(0)),
            None => (String::new(), 0),
        };
        if current_starter.is_empty() {
            return Outcome::error(INVALID_PARAMS, "Open your Career collection first.");
        }
        let source = format!("starter:{starter_id}");
        let stat_owned: i64 = sqlx::query_scalar("SELECT `value` FROM `stats` WHERE `user` = ? AND `counter` = ?")
            .bind(&key)
            .bind(format!("precon:{starter_id}"))
            .fetch_optional(&self.pool)
            .await
            .ok()
            .flatten()
            .unwrap_or(0);
        let deck_owned: Option<String> =
            sqlx::query_scalar("SELECT `id` FROM `career_decks` WHERE `user` = ? AND `source` = ? LIMIT 1")
                .bind(&key)
                .bind(&source)
                .fetch_optional(&self.pool)
                .await
                .ok()
                .flatten();
        if starter_id == current_starter || stat_owned > 0 || deck_owned.is_some() {
            return Outcome::error(INVALID_PARAMS, format!("You already own {starter_name}."));
        }
        let current_is_cmdr = data
            .starters
            .iter()
            .find(|s| s.get("id").and_then(Value::as_str) == Some(current_starter.as_str()))
            .is_some_and(is_commander_starter);
        let gift_used: i64 =
            sqlx::query_scalar("SELECT `value` FROM `stats` WHERE `user` = ? AND `counter` = 'commander_precon_gift'")
                .bind(&key)
                .fetch_optional(&self.pool)
                .await
                .ok()
                .flatten()
                .unwrap_or(0);
        let free = !current_is_cmdr && gift_used == 0;
        if !free && coins < PRECON_PRICE {
            return Outcome::error(
                INVALID_PARAMS,
                format!("{starter_name} costs {PRECON_PRICE} coins; you have {coins}."),
            );
        }
        let mut tx = match self.pool.begin().await {
            Ok(t) => t,
            Err(e) => return Outcome::error(INTERNAL_ERROR, e.to_string()),
        };
        if free {
            let _ = sqlx::query(
                "INSERT INTO `stats` (`user`, `counter`, `value`) VALUES (?, 'commander_precon_gift', 1) \
                 ON CONFLICT(`user`, `counter`) DO UPDATE SET `value` = `value` + 1",
            )
            .bind(&key)
            .execute(&mut *tx)
            .await;
        } else {
            let upd = sqlx::query("UPDATE `profile` SET `coins` = `coins` - ? WHERE `user` = ? AND `coins` >= ?")
                .bind(PRECON_PRICE)
                .bind(&key)
                .bind(PRECON_PRICE)
                .execute(&mut *tx)
                .await;
            if upd.map(|r| r.rows_affected()).unwrap_or(0) == 0 {
                return Outcome::error(
                    INVALID_PARAMS,
                    format!("{starter_name} costs {PRECON_PRICE} coins; you have {coins}."),
                );
            }
        }
        let mut cards_added: i64 = 0;
        if let Some(arr) = data.starter_cards.get(starter_id).and_then(Value::as_array) {
            for entry in arr {
                let name = entry.get("name").and_then(Value::as_str).unwrap_or("").trim();
                let rarity = entry.get("rarity").and_then(Value::as_str).unwrap_or("common").to_ascii_lowercase();
                if name.is_empty() || rarity == "land" {
                    continue;
                }
                let amount = entry.get("amount").and_then(Value::as_i64).unwrap_or(1).max(0);
                let set_code = entry.get("setCode").and_then(Value::as_str).unwrap_or("FDN");
                let card_number = entry.get("cardNumber").and_then(Value::as_str).unwrap_or("1");
                let have: i64 =
                    sqlx::query_scalar("SELECT COALESCE(SUM(`count`), 0) FROM `cards` WHERE `user` = ? AND `name` = ?")
                        .bind(&key)
                        .bind(name)
                        .fetch_one(&mut *tx)
                        .await
                        .unwrap_or(0);
                let add = amount.min((PLAYSET - have).max(0));
                if add > 0 {
                    let _ = sqlx::query(
                        "INSERT INTO `cards` (`user`, `set_code`, `card_number`, `name`, `rarity`, `count`) \
                         VALUES (?, ?, ?, ?, ?, ?) \
                         ON CONFLICT(`user`, `set_code`, `card_number`) DO UPDATE SET `count` = `count` + ?",
                    )
                    .bind(&key)
                    .bind(set_code)
                    .bind(card_number)
                    .bind(name)
                    .bind(&rarity)
                    .bind(add)
                    .bind(add)
                    .execute(&mut *tx)
                    .await;
                    cards_added += add;
                }
            }
        } else if let Some(cat) = catalog {
            let mut entries: Vec<Option<crate::catalog::Entry>> = Vec::new();
            let mut amounts: Vec<i64> = Vec::new();
            for zone in ["cards", "sideboard"] {
                if let Some(arr) = deck.get(zone).and_then(Value::as_array) {
                    for entry in arr {
                        let name = entry.get("cardName").and_then(Value::as_str).unwrap_or("").trim();
                        if name.is_empty() {
                            continue;
                        }
                        let set_code =
                            entry.get("setCode").and_then(Value::as_str).filter(|s| !s.is_empty()).map(str::to_string);
                        let number = entry
                            .get("cardNumber")
                            .and_then(Value::as_str)
                            .filter(|s| !s.is_empty())
                            .map(str::to_string);
                        let amount = entry.get("amount").and_then(Value::as_i64).unwrap_or(1).max(0);
                        entries.push(Some(crate::catalog::Entry { name: Some(name.to_string()), set_code, number }));
                        amounts.push(amount);
                    }
                }
            }
            if let Ok(views) = cat.lookup(&entries).await {
                for (view, amount) in views.iter().zip(amounts) {
                    let Some(name) = view.get("name").and_then(Value::as_str).filter(|s| !s.is_empty()) else {
                        continue;
                    };
                    let rarity = view.get("rarity").and_then(Value::as_str).unwrap_or("common").to_ascii_lowercase();
                    if rarity == "land" {
                        continue;
                    }
                    let set_code = view
                        .get("expansionSetCode")
                        .or_else(|| view.get("setCode"))
                        .and_then(Value::as_str)
                        .unwrap_or("FDN");
                    let card_number = view.get("cardNumber").and_then(Value::as_str).unwrap_or("1");
                    let have: i64 = sqlx::query_scalar(
                        "SELECT COALESCE(SUM(`count`), 0) FROM `cards` WHERE `user` = ? AND `name` = ?",
                    )
                    .bind(&key)
                    .bind(name)
                    .fetch_one(&mut *tx)
                    .await
                    .unwrap_or(0);
                    let add = amount.min((PLAYSET - have).max(0));
                    if add > 0 {
                        let _ = sqlx::query(
                            "INSERT INTO `cards` (`user`, `set_code`, `card_number`, `name`, `rarity`, `count`) \
                             VALUES (?, ?, ?, ?, ?, ?) \
                             ON CONFLICT(`user`, `set_code`, `card_number`) DO UPDATE SET `count` = `count` + ?",
                        )
                        .bind(&key)
                        .bind(set_code)
                        .bind(card_number)
                        .bind(name)
                        .bind(&rarity)
                        .bind(add)
                        .bind(add)
                        .execute(&mut *tx)
                        .await;
                        cards_added += add;
                    }
                }
            }
        }
        let _ = sqlx::query(
            "INSERT INTO `stats` (`user`, `counter`, `value`) VALUES (?, ?, 1) \
             ON CONFLICT(`user`, `counter`) DO UPDATE SET `value` = `value` + 1",
        )
        .bind(&key)
        .bind(format!("precon:{starter_id}"))
        .execute(&mut *tx)
        .await;
        let deck_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM `career_decks` WHERE `user` = ?")
            .bind(&key)
            .fetch_one(&mut *tx)
            .await
            .unwrap_or(0);
        let mut saved_deck = Value::Null;
        if deck_count < MAX_SAVED_DECKS {
            let has_active: i64 =
                sqlx::query_scalar("SELECT COUNT(*) FROM `career_decks` WHERE `user` = ? AND `active` = 1")
                    .bind(&key)
                    .fetch_one(&mut *tx)
                    .await
                    .unwrap_or(0);
            let active = has_active == 0;
            let deck_id = uuid::Uuid::new_v4().to_string();
            let now = now_ms();
            let mut deck_copy = deck.clone();
            if let Some(m) = deck_copy.as_object_mut() {
                m.insert("name".into(), json!(starter_name));
            }
            let deck_raw = serde_json::to_string(&deck_copy).unwrap_or_else(|_| "{}".into());
            let _ = sqlx::query(
                "INSERT INTO `career_decks` (`user`, `id`, `name`, `deck`, `source`, `active`, `updated`, `format`) \
                 VALUES (?, ?, ?, ?, ?, ?, ?, 'Variant Magic - Commander')",
            )
            .bind(&key)
            .bind(&deck_id)
            .bind(&starter_name)
            .bind(&deck_raw)
            .bind(&source)
            .bind(i64::from(active))
            .bind(now)
            .execute(&mut *tx)
            .await;
            saved_deck = json!({
                "id": deck_id,
                "name": starter_name,
                "format": "Variant Magic - Commander",
                "deck": deck_copy,
                "active": active,
                "updated": now,
                "updatedAt": now,
                "source": source,
            });
        }
        if let Err(e) = tx.commit().await {
            return Outcome::error(INTERNAL_ERROR, e.to_string());
        }
        let (_, profile) = self.profile_json(user).await;
        let mut out = json!({
            "starterId": starter_id,
            "free": free,
            "profile": profile,
            "acquired": true,
            "cardsAdded": cards_added,
        });
        if !saved_deck.is_null() {
            out["deck"] = saved_deck;
        }
        Outcome::Result(out)
    }

    /// Backfills the player's chosen starter deck into `career_decks` if `profile.starter` is set and no
    /// corresponding `career_decks` row exists (e.g. players who started before `careerStart` mirrored starters).
    async fn ensure_starter_deck_row(&self, user: &str) {
        let key = user_key(user);
        let Some(starter_id) = sqlx::query_scalar::<_, String>("SELECT `starter` FROM `profile` WHERE `user` = ?")
            .bind(&key)
            .fetch_optional(&self.pool)
            .await
            .ok()
            .flatten()
            .filter(|s| !s.trim().is_empty())
        else {
            return;
        };
        let source = format!("starter:{starter_id}");
        let existing: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM `career_decks` WHERE `user` = ? AND `source` = ?")
            .bind(&key)
            .bind(&source)
            .fetch_one(&self.pool)
            .await
            .unwrap_or(0);
        if existing > 0 {
            return;
        }
        let data = self.content();
        let Some(starter) =
            data.starters.iter().find(|s| s.get("id").and_then(Value::as_str) == Some(starter_id.as_str()))
        else {
            return;
        };
        let starter_name = starter.get("name").and_then(Value::as_str).unwrap_or(&starter_id).to_string();
        let is_cmdr = is_commander_starter(starter);
        let format = if is_cmdr { "Variant Magic - Commander" } else { "Constructed - Freeform" };
        // Only backfill automatically if they have no deck matching this starter's format (so explicit deletes stay deleted).
        let matching_count: i64 = if is_cmdr {
            sqlx::query_scalar(
                "SELECT COUNT(*) FROM `career_decks` WHERE `user` = ? AND LOWER(`format`) LIKE '%commander%'",
            )
            .bind(&key)
            .fetch_one(&self.pool)
            .await
            .unwrap_or(0)
        } else {
            sqlx::query_scalar(
                "SELECT COUNT(*) FROM `career_decks` WHERE `user` = ? AND LOWER(`format`) NOT LIKE '%commander%'",
            )
            .bind(&key)
            .fetch_one(&self.pool)
            .await
            .unwrap_or(0)
        };
        if matching_count > 0 {
            return;
        }
        let deck_file = starter.get("deck").or_else(|| starter.get("file")).and_then(Value::as_str).unwrap_or("");
        let Some(mut deck) =
            data.resolve_deck(&format!("starters/{deck_file}")).or_else(|| data.resolve_deck(deck_file))
        else {
            return;
        };
        if let Some(m) = deck.as_object_mut() {
            m.insert("name".into(), json!(starter_name));
        }
        let deck_raw = serde_json::to_string(&deck).unwrap_or_else(|_| "{}".into());
        let has_active: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM `career_decks` WHERE `user` = ? AND `active` = 1")
                .bind(&key)
                .fetch_one(&self.pool)
                .await
                .unwrap_or(0);
        let active = i64::from(has_active == 0);
        let deck_id = uuid::Uuid::new_v4().to_string();
        let _ = sqlx::query(
            "INSERT INTO `career_decks` (`user`, `id`, `name`, `deck`, `source`, `active`, `updated`, `format`) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&key)
        .bind(&deck_id)
        .bind(&starter_name)
        .bind(&deck_raw)
        .bind(&source)
        .bind(active)
        .bind(now_ms())
        .bind(format)
        .execute(&self.pool)
        .await;
    }

    async fn rpc_career_decks(&self, user: &str) -> Outcome {
        self.ensure_starter_deck_row(user).await;
        let key = user_key(user);
        let rows = sqlx::query(
            "SELECT `id`, `name`, `format`, `deck`, `active`, `updated`, `source` FROM `career_decks` \
             WHERE `user` = ? ORDER BY `active` DESC, `updated` DESC",
        )
        .bind(&key)
        .fetch_all(&self.pool)
        .await
        .unwrap_or_default();
        let out: Vec<Value> = rows
            .iter()
            .map(|r| {
                let deck_raw: String = r.try_get(3).unwrap_or_else(|_| "{}".into());
                let upd: i64 = r.try_get(5).unwrap_or(0);
                let mut obj = json!({
                    "id": r.try_get::<String, _>(0).unwrap_or_default(),
                    "name": r.try_get::<String, _>(1).unwrap_or_default(),
                    "format": r.try_get::<String, _>(2).unwrap_or_default(),
                    "deck": serde_json::from_str::<Value>(&deck_raw).unwrap_or_else(|_| json!({})),
                    "active": r.try_get::<i64, _>(4).unwrap_or(0) != 0,
                    "updated": upd,
                    "updatedAt": upd,
                });
                if let Some(src) = r.try_get::<Option<String>, _>(6).ok().flatten().filter(|s| !s.is_empty()) {
                    obj["source"] = json!(src);
                }
                obj
            })
            .collect();
        Outcome::Result(Value::Array(out))
    }

    async fn rpc_career_save_named_deck(&self, user: &str, params: &[Value]) -> Outcome {
        let key = user_key(user);
        let id = params
            .first()
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
        let name = params.get(1).and_then(Value::as_str).unwrap_or("Career Deck").trim();
        let deck = params.get(2).cloned().unwrap_or_else(|| json!({"cards": [], "sideboard": []}));
        if let Err(err) = self.validate_career_deck_ownership(user, &deck).await {
            return err;
        }
        let activate = params.get(3).and_then(Value::as_bool).unwrap_or(false);
        let format = params.get(4).and_then(Value::as_str).unwrap_or("Constructed - Freeform");
        let now = now_ms();
        if activate {
            let _ = sqlx::query("UPDATE `career_decks` SET `active` = 0 WHERE `user` = ?")
                .bind(&key)
                .execute(&self.pool)
                .await;
        }
        let _ = sqlx::query(
            "INSERT OR REPLACE INTO `career_decks` (`user`, `id`, `name`, `deck`, `source`, `active`, `updated`, `format`) \
             VALUES (?, ?, ?, ?, NULL, ?, ?, ?)",
        )
        .bind(&key)
        .bind(&id)
        .bind(name)
        .bind(deck.to_string())
        .bind(i64::from(activate))
        .bind(now)
        .bind(format)
        .execute(&self.pool)
        .await;
        Outcome::Result(json!({
            "id": id,
            "name": name,
            "format": format,
            "deck": deck,
            "active": activate,
            "updated": now,
            "updatedAt": now,
        }))
    }

    async fn rpc_career_select_deck(&self, user: &str, params: &[Value]) -> Outcome {
        let key = user_key(user);
        let id = params.first().and_then(Value::as_str).unwrap_or("");
        let _ =
            sqlx::query("UPDATE `career_decks` SET `active` = 0 WHERE `user` = ?").bind(&key).execute(&self.pool).await;
        let _ = sqlx::query("UPDATE `career_decks` SET `active` = 1 WHERE `id` = ? AND `user` = ?")
            .bind(id)
            .bind(&key)
            .execute(&self.pool)
            .await;
        let row = sqlx::query(
            "SELECT `id`, `name`, `format`, `deck`, `updated` FROM `career_decks` WHERE `id` = ? AND `user` = ?",
        )
        .bind(id)
        .bind(&key)
        .fetch_optional(&self.pool)
        .await
        .ok()
        .flatten();
        match row {
            Some(r) => {
                let upd: i64 = r.try_get(4).unwrap_or(0);
                Outcome::Result(json!({
                    "id": r.try_get::<String, _>(0).unwrap_or_default(),
                    "name": r.try_get::<String, _>(1).unwrap_or_default(),
                    "format": r.try_get::<String, _>(2).unwrap_or_default(),
                    "deck": serde_json::from_str::<Value>(&r.try_get::<String, _>(3).unwrap_or_default()).unwrap_or_else(|_| json!({})),
                    "active": true,
                    "updated": upd,
                    "updatedAt": upd,
                }))
            }
            None => Outcome::error(INVALID_PARAMS, "Deck not found"),
        }
    }

    async fn rpc_career_delete_deck(&self, user: &str, params: &[Value]) -> Outcome {
        let key = user_key(user);
        let id = params.first().and_then(Value::as_str).unwrap_or("");
        let deleted = sqlx::query("DELETE FROM `career_decks` WHERE `id` = ? AND `user` = ?")
            .bind(id)
            .bind(&key)
            .execute(&self.pool)
            .await
            .map(|r| r.rows_affected() > 0)
            .unwrap_or(false);
        Outcome::Result(Value::Bool(deleted))
    }

    async fn shop_opened_by(&self) -> HashMap<String, String> {
        let data = self.content();
        let mut opened_by = HashMap::new();
        for camp in &data.campaigns {
            let camp_name = camp.get("name").and_then(Value::as_str).unwrap_or("");
            if let Some(chapters) = camp.get("chapters").and_then(Value::as_array) {
                for ch in chapters {
                    if let Some(us) = ch.get("unlockSet").and_then(Value::as_str).filter(|s| !s.is_empty()) {
                        let cname = ch.get("name").and_then(Value::as_str).unwrap_or("");
                        let label = match (camp_name.is_empty(), cname.is_empty()) {
                            (false, false) => format!("{camp_name}: {cname}"),
                            (true, _) => cname.to_string(),
                            (_, true) => camp_name.to_string(),
                        };
                        opened_by.entry(us.to_string()).or_insert(label);
                    }
                }
            }
        }
        opened_by
    }

    async fn shop_shelf_for(&self, user: &str, catalog: Option<&Catalog>) -> Vec<Value> {
        let key = user_key(user);
        let opened_by = self.shop_opened_by().await;
        let unlocked_rows: Vec<String> = sqlx::query_scalar("SELECT set_code FROM set_unlocks WHERE user = ?")
            .bind(&key)
            .fetch_all(&self.pool)
            .await
            .unwrap_or_default();
        let unlocked: HashSet<String> = unlocked_rows.into_iter().collect();

        let mut open = Vec::new();
        let mut locked = Vec::new();
        if let Some(cat) = catalog {
            for item in cat.shop_sets(now_ms()).await {
                let mut obj = serde_json::Map::new();
                obj.insert("setCode".into(), json!(item.set_code));
                obj.insert("name".into(), json!(item.name));
                obj.insert("releaseDate".into(), json!(item.release_date_str));
                obj.insert("price".into(), json!(100));
                obj.insert("category".into(), json!(item.category));
                if let Some(cover) = item.cover {
                    obj.insert("cover".into(), cover);
                }
                if let Some(chapter_name) = opened_by.get(&item.set_code) {
                    obj.insert("unlockedBy".into(), json!(chapter_name));
                    if unlocked.contains(&item.set_code) {
                        obj.insert("locked".into(), json!(false));
                        open.push(Value::Object(obj));
                    } else {
                        obj.insert("locked".into(), json!(true));
                        locked.push(Value::Object(obj));
                    }
                } else {
                    obj.insert("locked".into(), json!(false));
                    open.push(Value::Object(obj));
                }
            }
        }
        if open.is_empty() && locked.is_empty() {
            open.push(json!({
                "setCode": "FDN",
                "name": "Foundations",
                "releaseDate": "2024-11-15",
                "price": 100,
                "category": "standard",
                "locked": false,
            }));
        }
        open.extend(locked);
        open
    }

    async fn rpc_career_shop(&self, user: &str, catalog: Option<&Catalog>) -> Outcome {
        Outcome::Result(Value::Array(self.shop_shelf_for(user, catalog).await))
    }

    async fn rpc_career_buy_pack(&self, user: &str, params: &[Value], catalog: Option<&Catalog>) -> Outcome {
        let key = user_key(user);
        self.ensure_profile(user).await;
        let requested = params.first().and_then(Value::as_str).unwrap_or("").trim();
        let set_code = if requested.is_empty() { "FDN" } else { requested };

        if catalog.is_some() {
            let shelf = self.shop_shelf_for(user, catalog).await;
            let allowed = shelf.iter().any(|s| {
                s.get("setCode").and_then(Value::as_str).is_some_and(|c| c.eq_ignore_ascii_case(set_code))
                    && !s.get("locked").and_then(Value::as_bool).unwrap_or(false)
            });
            if !allowed {
                return Outcome::error(INVALID_PARAMS, format!("The shop has no packs of {set_code}."));
            }
        }

        let mut raw_cards = Vec::new();
        if let Some(cat) = catalog {
            if let Ok((info, pool)) = cat.booster_pool(set_code).await {
                let mut rng = SeededRng::new(now_ms() as u64 ^ (uuid::Uuid::new_v4().as_u128() as u64));
                raw_cards = generate_booster(&info, &pool, &mut rng);
            }
        }

        let mut tx = match self.pool.begin().await {
            Ok(tx) => tx,
            Err(e) => return Outcome::error(INTERNAL_ERROR, e.to_string()),
        };
        let row = sqlx::query("SELECT coins, pack_tokens FROM profile WHERE user = ?")
            .bind(&key)
            .fetch_optional(&mut *tx)
            .await
            .ok()
            .flatten();
        let (coins, pack_tokens) = match row {
            Some(r) => (r.try_get::<i64, _>(0).unwrap_or(0), r.try_get::<i64, _>(1).unwrap_or(0)),
            None => (0, 0),
        };
        if pack_tokens > 0 {
            let _ = sqlx::query("UPDATE profile SET pack_tokens = pack_tokens - 1 WHERE user = ?")
                .bind(&key)
                .execute(&mut *tx)
                .await;
        } else if coins >= 100 {
            let _ =
                sqlx::query("UPDATE profile SET coins = coins - 100 WHERE user = ?").bind(&key).execute(&mut *tx).await;
        } else {
            return Outcome::error(INVALID_PARAMS, format!("A pack costs 100 coins; you have {coins}."));
        }

        let mut cards_out = Vec::with_capacity(raw_cards.len());
        for c in raw_cards {
            let rarity = normalize_career_rarity(&c.rarity, &c.name);
            let mut obj = json!({
                "name": c.name,
                "setCode": c.set_code,
                "cardNumber": c.card_number,
                "rarity": rarity,
            });
            if rarity != "land" {
                let owned: i64 =
                    sqlx::query_scalar("SELECT COALESCE(SUM(count), 0) FROM cards WHERE user = ? AND name = ?")
                        .bind(&key)
                        .bind(&c.name)
                        .fetch_one(&mut *tx)
                        .await
                        .unwrap_or(0);
                if owned >= 4 {
                    match rarity {
                        "common" => {
                            let _ = sqlx::query("UPDATE profile SET coins = coins + 5 WHERE user = ?")
                                .bind(&key)
                                .execute(&mut *tx)
                                .await;
                            obj["convertedTo"] = json!("coins");
                        }
                        "uncommon" => {
                            let _ = sqlx::query("UPDATE profile SET coins = coins + 10 WHERE user = ?")
                                .bind(&key)
                                .execute(&mut *tx)
                                .await;
                            obj["convertedTo"] = json!("coins");
                        }
                        "mythic" => {
                            let _ = sqlx::query("UPDATE profile SET wc_mythic = wc_mythic + 1 WHERE user = ?")
                                .bind(&key)
                                .execute(&mut *tx)
                                .await;
                            obj["convertedTo"] = json!("wildcard");
                        }
                        _ => {
                            let _ = sqlx::query("UPDATE profile SET wc_rare = wc_rare + 1 WHERE user = ?")
                                .bind(&key)
                                .execute(&mut *tx)
                                .await;
                            obj["convertedTo"] = json!("wildcard");
                        }
                    }
                } else {
                    let _ = sqlx::query(
                        "INSERT INTO cards (user, set_code, card_number, name, rarity, count) VALUES (?, ?, ?, ?, ?, 1) \
                         ON CONFLICT(user, set_code, card_number) DO UPDATE SET count = count + 1",
                    )
                    .bind(&key)
                    .bind(&c.set_code)
                    .bind(&c.card_number)
                    .bind(&c.name)
                    .bind(rarity)
                    .execute(&mut *tx)
                    .await;
                }
            }
            cards_out.push(obj);
        }
        let _ = sqlx::query(
            "INSERT INTO stats (user, counter, value) VALUES (?, 'packs_opened', 1) \
             ON CONFLICT(user, counter) DO UPDATE SET value = value + 1",
        )
        .bind(&key)
        .execute(&mut *tx)
        .await;
        if let Err(e) = tx.commit().await {
            return Outcome::error(INTERNAL_ERROR, e.to_string());
        }
        let (_, prof) = self.profile_json(user).await;
        Outcome::Result(json!({
            "setCode": set_code,
            "cards": cards_out,
            "profile": prof,
            "coins": prof["coins"],
        }))
    }

    async fn rpc_career_daily(&self, user: &str) -> Outcome {
        let key = user_key(user);
        let (day, _) = crate::career::utc_day_and_week(now_ms());
        let row = sqlx::query("SELECT wins, games, person_games FROM daily WHERE user = ? AND day = ?")
            .bind(&key)
            .bind(&day)
            .fetch_optional(&self.pool)
            .await
            .ok()
            .flatten();
        let (wins, games, person_games) = match row {
            Some(r) => (
                r.try_get::<i64, _>(0).unwrap_or(0),
                r.try_get::<i64, _>(1).unwrap_or(0),
                r.try_get::<i64, _>(2).unwrap_or(0),
            ),
            None => (0, 0, 0),
        };
        let data = self.content();
        let ladder: Vec<i64> = data
            .rewards
            .get("dailyWinCoins")
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(Value::as_i64).collect())
            .filter(|v: &Vec<i64>| !v.is_empty())
            .unwrap_or_else(|| vec![30, 25, 25, 20, 20, 15, 15, 10, 10, 10]);
        let first_win_xp = data.rewards.get("firstWinXp").and_then(Value::as_i64).unwrap_or(60);
        let first_person_xp = data.rewards.get("firstPersonGameXp").and_then(Value::as_i64).unwrap_or(40);
        Outcome::Result(json!({
            "day": day,
            "wins": wins,
            "games": games,
            "winCoins": ladder,
            "nextWin": wins + 1,
            "firstWinPaid": wins > 0,
            "firstPersonGamePaid": person_games > 0,
            "firstWinXp": first_win_xp,
            "firstPersonGameXp": first_person_xp,
        }))
    }

    async fn rpc_career_weekly(&self, user: &str) -> Outcome {
        let key = user_key(user);
        let (_, week) = crate::career::utc_day_and_week(now_ms());
        let wins: i64 = sqlx::query_scalar("SELECT wins FROM weekly WHERE user = ? AND week = ?")
            .bind(&key)
            .bind(&week)
            .fetch_optional(&self.pool)
            .await
            .ok()
            .flatten()
            .unwrap_or(0);
        let goals = [5i64, 10, 15];
        let next_goal = goals.into_iter().find(|&g| g > wins).unwrap_or(0);
        Outcome::Result(json!({
            "week": week,
            "wins": wins,
            "goals": goals,
            "nextGoal": next_goal,
        }))
    }

    async fn rpc_career_set_progress(&self, user: &str, catalog: Option<&Catalog>) -> Outcome {
        let Some(cat) = catalog else {
            return Outcome::Result(json!([]));
        };
        let key = user_key(user);
        let rows = sqlx::query("SELECT DISTINCT set_code, name FROM cards WHERE user = ?")
            .bind(&key)
            .fetch_all(&self.pool)
            .await
            .unwrap_or_default();
        let mut owned_names: HashSet<String> = HashSet::new();
        let mut set_codes: Vec<String> = Vec::new();
        let mut seen_sets: HashSet<String> = HashSet::new();
        for r in rows {
            let sc: String = r.try_get(0).unwrap_or_default();
            let name: String = r.try_get(1).unwrap_or_default();
            owned_names.insert(name);
            if !sc.is_empty() && seen_sets.insert(sc.to_ascii_lowercase()) {
                set_codes.push(sc);
            }
        }
        let mut out: Vec<(f64, String, Value)> = Vec::new();
        for sc in set_codes {
            let Some((set_name, names)) = cat.set_nonbasic_names(&sc).await else { continue };
            let total = names.len();
            if total == 0 {
                continue;
            }
            let owned = names.iter().filter(|n| owned_names.contains(*n)).count();
            let ratio = owned as f64 / total as f64;
            out.push((
                ratio,
                set_name.clone(),
                json!({
                    "setCode": sc,
                    "name": set_name,
                    "owned": owned,
                    "total": total,
                }),
            ));
        }
        out.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
        Outcome::Result(Value::Array(out.into_iter().map(|(_, _, v)| v).collect()))
    }

    async fn load_campaign_progress(&self, user_key: &str) -> HashMap<String, HashMap<String, String>> {
        let rows = sqlx::query("SELECT campaign, node, COALESCE(choice, '') FROM campaign_nodes WHERE user = ?")
            .bind(user_key)
            .fetch_all(&self.pool)
            .await
            .unwrap_or_default();
        let mut progress: HashMap<String, HashMap<String, String>> = HashMap::new();
        for r in rows {
            let camp: String = r.try_get(0).unwrap_or_default();
            let node: String = r.try_get(1).unwrap_or_default();
            let choice: String = r.try_get(2).unwrap_or_default();
            progress.entry(camp).or_default().insert(node, choice);
        }
        progress
    }

    async fn rpc_career_campaigns(&self, user: &str) -> Outcome {
        let key = user_key(user);
        let data = self.content();
        let progress = self.load_campaign_progress(&key).await;
        let mut views = Vec::with_capacity(data.campaigns.len());

        for camp in &data.campaigns {
            let cid = camp.get("id").and_then(Value::as_str).unwrap_or("");
            let done_map = progress.get(cid);
            let empty_map = HashMap::new();
            let done = done_map.unwrap_or(&empty_map);
            let missing = campaign_missing(camp, &data.campaigns, &progress);
            let is_open = missing.is_empty();
            let bosses_beaten = campaign_bosses(camp, done);
            let mut done_count = 0i64;
            let mut total_count = 0i64;
            let mut chapters_view = Vec::new();

            if let Some(chapters) = camp.get("chapters").and_then(Value::as_array) {
                for ch in chapters {
                    let mut all_nodes_done = true;
                    let mut nodes_view = Vec::new();
                    if let Some(nodes) = ch.get("nodes").and_then(Value::as_array) {
                        for node in nodes {
                            let nid = node.get("id").and_then(Value::as_str).unwrap_or("");
                            let mut nv = serde_json::Map::new();
                            for f in [
                                "id",
                                "type",
                                "name",
                                "text",
                                "boss",
                                "requires",
                                "reward",
                                "options",
                                "lesson",
                                "tips",
                                "sideboard",
                                "hint",
                            ] {
                                if let Some(val) = node.get(f) {
                                    nv.insert(f.into(), val.clone());
                                }
                            }
                            if let Some(opp) = node.get("opponent").filter(|v| v.is_object()) {
                                if let Some(sk) = opp.get("skill") {
                                    nv.insert("skill".into(), sk.clone());
                                }
                                if let Some(tw) = opp.get("twists") {
                                    nv.insert("twists".into(), tw.clone());
                                }
                                if let Some(dk) = opp.get("deck").and_then(Value::as_str) {
                                    if let Some(cover) = data
                                        .cover_of_deck(&format!("campaigns/decks/{dk}"))
                                        .or_else(|| data.cover_of_deck(dk))
                                    {
                                        nv.insert("cover".into(), cover);
                                    }
                                }
                                if let Some(oname) = opp.get("name") {
                                    nv.insert("opponentName".into(), oname.clone());
                                }
                                if let Some(b) = node.get("before") {
                                    nv.insert("before".into(), b.clone());
                                }
                                if let Some(a) = node.get("after") {
                                    nv.insert("after".into(), a.clone());
                                }
                                let deck_name = if node.get("deck").is_some_and(|v| !v.is_null()) {
                                    node.get("deckName")
                                } else {
                                    ch.get("deckName")
                                };
                                if let Some(dn) = deck_name {
                                    nv.insert("deckName".into(), dn.clone());
                                }
                                let gtype = node
                                    .get("gameType")
                                    .and_then(Value::as_str)
                                    .or_else(|| camp.get("gameType").and_then(Value::as_str))
                                    .unwrap_or("Two Player Duel");
                                nv.insert("gameType".into(), json!(gtype));
                                let wins_needed = node.get("winsNeeded").and_then(Value::as_i64).unwrap_or(1).max(1);
                                nv.insert("winsNeeded".into(), json!(wins_needed));
                            }
                            if let Some(opps) = node.get("opponents").and_then(Value::as_array) {
                                if !opps.is_empty() {
                                    let others: Vec<Value> = opps
                                        .iter()
                                        .map(|other| {
                                            let mut s = serde_json::Map::new();
                                            if let Some(n) = other.get("name") {
                                                s.insert("name".into(), n.clone());
                                            }
                                            if let Some(sk) = other.get("skill") {
                                                s.insert("skill".into(), sk.clone());
                                            }
                                            if let Some(dk) = other.get("deck").and_then(Value::as_str) {
                                                if let Some(cover) = data
                                                    .cover_of_deck(&format!("campaigns/decks/{dk}"))
                                                    .or_else(|| data.cover_of_deck(dk))
                                                {
                                                    s.insert("cover".into(), cover);
                                                }
                                            }
                                            Value::Object(s)
                                        })
                                        .collect();
                                    nv.insert("others".into(), Value::Array(others));
                                }
                            }
                            if let Some(trial) = node.get("trial").filter(|v| v.is_object()) {
                                let obj = trial.get("objective").and_then(Value::as_str).unwrap_or("win");
                                nv.insert("objective".into(), json!(obj));
                            }
                            if let Some(choice) = done.get(nid) {
                                nv.insert("state".into(), json!("done"));
                                if !choice.is_empty() {
                                    nv.insert("choice".into(), json!(choice));
                                }
                                done_count += 1;
                            } else {
                                let st = if is_open && campaign_node_open(node, done) { "open" } else { "locked" };
                                nv.insert("state".into(), json!(st));
                                all_nodes_done = false;
                            }
                            total_count += 1;
                            nodes_view.push(Value::Object(nv));
                        }
                    }
                    let mut cv = serde_json::Map::new();
                    for f in ["id", "name", "color", "text", "deckName", "unlockSet"] {
                        if let Some(val) = ch.get(f) {
                            cv.insert(f.into(), val.clone());
                        }
                    }
                    cv.insert("done".into(), json!(all_nodes_done));
                    cv.insert("nodes".into(), Value::Array(nodes_view));
                    chapters_view.push(Value::Object(cv));
                }
            }

            let mut cv = serde_json::Map::new();
            for f in [
                "id", "name", "text", "prologue", "school", "format", "order", "colors", "summary", "deckType",
                "gameType", "requires",
            ] {
                if let Some(val) = camp.get(f) {
                    cv.insert(f.into(), val.clone());
                }
            }
            cv.insert("open".into(), json!(is_open));
            cv.insert("missing".into(), json!(missing));
            cv.insert("bosses".into(), json!(bosses_beaten));
            cv.insert("chapters".into(), Value::Array(chapters_view));
            cv.insert("done".into(), json!(done_count));
            cv.insert("total".into(), json!(total_count));
            views.push(Value::Object(cv));
        }

        Outcome::Result(Value::Array(views))
    }

    async fn apply_campaign_reward_tx(
        &self,
        tx: &mut sqlx::SqliteConnection,
        user_key: &str,
        reward: Option<&Value>,
        unlock_set: Option<&str>,
        now: i64,
    ) -> (i64, i64, i64, Option<String>) {
        let mut coins = 0i64;
        let mut xp = 0i64;
        let mut packs = 0i64;
        let mut unlocked_set = None;
        if let Some(r) = reward.and_then(Value::as_object) {
            coins = r.get("coins").and_then(Value::as_i64).unwrap_or(0);
            xp = r.get("xp").and_then(Value::as_i64).unwrap_or(0);
            packs = r.get("packs").and_then(Value::as_i64).unwrap_or(0);
            if coins > 0 || xp > 0 || packs > 0 {
                let _ = sqlx::query(
                    "UPDATE profile SET coins = coins + ?, xp = xp + ?, pack_tokens = pack_tokens + ? WHERE user = ?",
                )
                .bind(coins)
                .bind(xp)
                .bind(packs)
                .bind(user_key)
                .execute(&mut *tx)
                .await;
            }
            if let Some(wc) = r.get("wildcard").and_then(Value::as_str) {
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
            if let Some(us) = r.get("unlockSet").and_then(Value::as_str).filter(|s| !s.is_empty()) {
                unlocked_set = Some(us.to_string());
            }
        }
        if unlocked_set.is_none() {
            if let Some(us) = unlock_set.filter(|s| !s.is_empty()) {
                unlocked_set = Some(us.to_string());
            }
        }
        if let Some(ref us) = unlocked_set {
            let _ = sqlx::query("INSERT OR IGNORE INTO set_unlocks (user, set_code, at) VALUES (?, ?, ?)")
                .bind(user_key)
                .bind(us)
                .bind(now)
                .execute(&mut *tx)
                .await;
        }
        (coins, xp, packs, unlocked_set)
    }

    async fn apply_campaign_reward(
        &self,
        user_key: &str,
        reward: Option<&Value>,
        unlock_set: Option<&str>,
        now: i64,
    ) -> (i64, i64, i64, Option<String>) {
        let Ok(mut tx) = self.pool.begin().await else {
            return (0, 0, 0, None);
        };
        let out = self.apply_campaign_reward_tx(&mut tx, user_key, reward, unlock_set, now).await;
        let _ = tx.commit().await;
        out
    }

    async fn rpc_career_campaign_choose(&self, user: &str, params: &[Value]) -> Outcome {
        let key = user_key(user);
        self.ensure_profile(user).await;
        let campaign_id = params.first().and_then(Value::as_str).unwrap_or("");
        let node_id = params.get(1).and_then(Value::as_str).unwrap_or("");
        let option_id = params.get(2).and_then(Value::as_str).unwrap_or("");
        let data = self.content();
        let Some((camp, _chapter, node)) = data.find_campaign_node(campaign_id, node_id) else {
            return Outcome::error(INVALID_PARAMS, format!("There is no node {node_id} in {campaign_id}."));
        };
        if node.get("type").and_then(Value::as_str) != Some("choice") {
            return Outcome::error(INVALID_PARAMS, "That node isn't a choice.");
        }
        let progress = self.load_campaign_progress(&key).await;
        if !campaign_missing(camp, &data.campaigns, &progress).is_empty() {
            let cname = camp.get("name").and_then(Value::as_str).unwrap_or(campaign_id);
            return Outcome::error(INVALID_PARAMS, format!("{cname} isn't open yet."));
        }
        let empty = HashMap::new();
        let done = progress.get(campaign_id).unwrap_or(&empty);
        if done.contains_key(node_id) {
            return Outcome::error(INVALID_PARAMS, "You already made that choice.");
        }
        if !campaign_node_open(node, done) {
            return Outcome::error(INVALID_PARAMS, "That choice isn't open yet.");
        }
        let Some(opt) = node
            .get("options")
            .and_then(Value::as_array)
            .and_then(|arr| arr.iter().find(|o| o.get("id").and_then(Value::as_str) == Some(option_id)))
        else {
            return Outcome::error(INVALID_PARAMS, "That isn't one of the options.");
        };
        let now = now_ms();
        let _ = sqlx::query(
            "INSERT OR IGNORE INTO campaign_nodes (user, campaign, node, done_at, choice) VALUES (?, ?, ?, ?, ?)",
        )
        .bind(&key)
        .bind(campaign_id)
        .bind(node_id)
        .bind(now)
        .bind(option_id)
        .execute(&self.pool)
        .await;
        let (coins, xp, packs, unlocked_set) = self.apply_campaign_reward(&key, opt.get("reward"), None, now).await;
        let title = node.get("name").and_then(Value::as_str).unwrap_or(node_id);
        let text = opt.get("text").and_then(Value::as_str).unwrap_or("");
        Outcome::Result(json!({
            "career": true,
            "won": true,
            "coins": coins,
            "xp": xp,
            "packs": packs,
            "mode": {
                "kind": "campaign",
                "title": title,
                "lines": [text],
                "coins": coins,
                "xp": xp,
                "unlockedSet": unlocked_set,
            },
        }))
    }

    async fn add_stat(&self, key: &str, counter: &str, delta: i64) {
        let _ = sqlx::query(
            "INSERT INTO `stats` (`user`, `counter`, `value`) VALUES (?, ?, ?) \
             ON CONFLICT(`user`, `counter`) DO UPDATE SET `value` = `value` + excluded.`value`",
        )
        .bind(key)
        .bind(counter)
        .bind(delta)
        .execute(&self.pool)
        .await;
    }

    async fn grant_coins_xp_tx(&self, tx: &mut sqlx::SqliteConnection, key: &str, coins: i64, xp: i64) {
        if coins == 0 && xp == 0 {
            return;
        }
        let _ = sqlx::query("UPDATE `profile` SET `coins` = `coins` + ?, `xp` = `xp` + ? WHERE `user` = ?")
            .bind(coins)
            .bind(xp)
            .bind(key)
            .execute(tx)
            .await;
    }

    async fn claim_first_win_stat_tx(&self, tx: &mut sqlx::SqliteConnection, key: &str, counter: &str) -> bool {
        let inserted = sqlx::query(
            "INSERT INTO `stats` (`user`, `counter`, `value`) VALUES (?, ?, 1) \
             ON CONFLICT(`user`, `counter`) DO NOTHING",
        )
        .bind(key)
        .bind(counter)
        .execute(&mut *tx)
        .await
        .map(|r| r.rows_affected() == 1)
        .unwrap_or(false);
        if !inserted {
            let _ = sqlx::query("UPDATE `stats` SET `value` = `value` + 1 WHERE `user` = ? AND `counter` = ?")
                .bind(key)
                .bind(counter)
                .execute(&mut *tx)
                .await;
        }
        inserted
    }

    async fn add_stat_tx(&self, tx: &mut sqlx::SqliteConnection, key: &str, counter: &str, delta: i64) {
        let _ = sqlx::query(
            "INSERT INTO `stats` (`user`, `counter`, `value`) VALUES (?, ?, ?) \
             ON CONFLICT(`user`, `counter`) DO UPDATE SET `value` = `value` + excluded.`value`",
        )
        .bind(key)
        .bind(counter)
        .bind(delta)
        .execute(tx)
        .await;
    }

    async fn grant_limited_cards_to_collection(&self, key: &str, cards: &[LimitedCard]) -> Vec<LimitedCard> {
        let mut added = Vec::new();
        for c in cards {
            let rarity = normalize_career_rarity(&c.rarity, &c.name);
            if rarity == "land" {
                continue;
            }
            let current: i64 = sqlx::query_scalar(
                "SELECT COALESCE(SUM(`count`), 0) FROM `cards` WHERE `user` = ? AND LOWER(`name`) = LOWER(?)",
            )
            .bind(key)
            .bind(&c.name)
            .fetch_optional(&self.pool)
            .await
            .ok()
            .flatten()
            .unwrap_or(0);
            if current >= 4 {
                continue;
            }
            let _ = sqlx::query(
                "INSERT INTO `cards` (`user`, `set_code`, `card_number`, `name`, `rarity`, `count`) \
                 VALUES (?, ?, ?, ?, ?, 1) \
                 ON CONFLICT(`user`, `set_code`, `card_number`) DO UPDATE SET `count` = `count` + 1",
            )
            .bind(key)
            .bind(&c.set_code)
            .bind(&c.card_number)
            .bind(&c.name)
            .bind(rarity)
            .execute(&self.pool)
            .await;
            added.push(c.clone());
        }
        added
    }

    #[allow(clippy::too_many_arguments)]
    async fn record_solo_score(
        &self,
        mode: &str,
        board: &str,
        key: &str,
        v1: Option<i64>,
        v2: Option<i64>,
        lower_is_better: bool,
        now: i64,
    ) {
        let Some(solo) = self.solo_pool() else { return };
        let existing =
            sqlx::query("SELECT `v1`, `v2`, `attempts` FROM `scores` WHERE `mode` = ? AND `board` = ? AND `user` = ?")
                .bind(mode)
                .bind(board)
                .bind(key)
                .fetch_optional(&solo)
                .await
                .ok()
                .flatten();
        let (prev_v1, prev_v2, attempts): (Option<i64>, Option<i64>, i64) = match existing {
            Some(r) => (
                r.try_get::<Option<i64>, _>(0).ok().flatten(),
                r.try_get::<Option<i64>, _>(1).ok().flatten(),
                r.try_get::<i64, _>(2).unwrap_or(0),
            ),
            None => (None, None, 0),
        };
        let (best_v1, best_v2) = match (prev_v1, v1) {
            (Some(old), Some(new)) => {
                let better = if lower_is_better { new < old } else { new > old };
                if better || (new == old && v2.unwrap_or(i64::MIN) > prev_v2.unwrap_or(i64::MIN)) {
                    (Some(new), v2.or(prev_v2))
                } else {
                    (Some(old), prev_v2)
                }
            }
            (None, Some(new)) => (Some(new), v2),
            (old, None) => (old, prev_v2),
        };
        let _ = sqlx::query(
            "INSERT INTO `scores` (`mode`, `board`, `user`, `v1`, `v2`, `attempts`, `detail`, `at`) \
             VALUES (?, ?, ?, ?, ?, ?, '', ?) \
             ON CONFLICT(`mode`, `board`, `user`) DO UPDATE SET `v1` = excluded.`v1`, `v2` = excluded.`v2`, \
             `attempts` = MAX(`scores`.`attempts`, excluded.`attempts`), `at` = excluded.`at`",
        )
        .bind(mode)
        .bind(board)
        .bind(key)
        .bind(best_v1)
        .bind(best_v2)
        .bind(attempts.max(1))
        .bind(now)
        .execute(&solo)
        .await;
    }

    async fn bump_solo_attempt(&self, mode: &str, board: &str, key: &str, now: i64) {
        let Some(solo) = self.solo_pool() else { return };
        let _ = sqlx::query(
            "INSERT INTO `scores` (`mode`, `board`, `user`, `v1`, `v2`, `attempts`, `detail`, `at`) \
             VALUES (?, ?, ?, NULL, NULL, 1, '', ?) \
             ON CONFLICT(`mode`, `board`, `user`) DO UPDATE SET `attempts` = `attempts` + 1, `at` = excluded.`at`",
        )
        .bind(mode)
        .bind(board)
        .bind(key)
        .bind(now)
        .execute(&solo)
        .await;
    }

    /// Updates campaign node progress, gauntlet, limited, puzzle, challenge, horde, archenemy, and 2HG state after a standalone match finishes.
    pub async fn record_mode_outcome(
        &self,
        user: &str,
        kind: &str,
        opponent: Option<&str>,
        won: bool,
        turns: u32,
        now: i64,
    ) {
        self.record_mode_outcome_with_summary(user, kind, opponent, won, turns, &Value::Null, now).await;
    }

    /// Updates mode progress using optional host end-of-game summary metadata (such as Horde turns survived).
    #[allow(clippy::too_many_arguments)]
    pub async fn record_mode_outcome_with_summary(
        &self,
        user: &str,
        kind: &str,
        opponent: Option<&str>,
        won: bool,
        turns: u32,
        summary: &Value,
        now: i64,
    ) {
        let key = user_key(user);
        let data = self.content();
        match kind {
            "gauntlet" => self.add_stat(&key, "games_mode_gauntlet", 1).await,
            "horde" => self.add_stat(&key, "games_mode_horde", 1).await,
            "archenemy" => self.add_stat(&key, "games_mode_archenemy", 1).await,
            "thg" => self.add_stat(&key, "games_mode_thg", 1).await,
            "limited" => self.add_stat(&key, "games_format_limited", 1).await,
            _ => {}
        }
        let Some(opp) = opponent else { return };
        match kind {
            "campaign" | "trial" if won => {
                let Some(rest) = opp.strip_prefix("campaign:") else { return };
                let Some((cid, nid)) = rest.split_once(':') else { return };
                let Some((_camp, chapter, node)) = data.find_campaign_node(cid, nid) else { return };
                let Ok(mut tx) = self.pool.begin().await else { return };
                let inserted = sqlx::query(
                    "INSERT OR IGNORE INTO campaign_nodes (user, campaign, node, done_at, choice) VALUES (?, ?, ?, ?, '')",
                )
                .bind(&key)
                .bind(cid)
                .bind(nid)
                .bind(now)
                .execute(&mut *tx)
                .await
                .map(|r| r.rows_affected() == 1)
                .unwrap_or(false);
                if inserted {
                    let is_boss = campaign_boss_of(chapter)
                        .and_then(|b| b.get("id").and_then(Value::as_str))
                        .is_some_and(|bid| bid == nid);
                    let ch_unlock = if is_boss { chapter.get("unlockSet").and_then(Value::as_str) } else { None };
                    let _ = self.apply_campaign_reward_tx(&mut tx, &key, node.get("reward"), ch_unlock, now).await;
                }
                let _ = tx.commit().await;
            }
            "gauntlet" => {
                let rest = opp.strip_prefix("gauntlet:").unwrap_or(opp);
                let (run_id, expected_node) = match rest.split_once(':') {
                    Some((r, n)) => (r, Some(n)),
                    None => (rest, None),
                };
                crate::gauntlet::record_match_result(&self.pool, &data, &key, run_id, expected_node, won, now).await;
            }
            "limited" => {
                let run_id = opp.strip_prefix("limited:").unwrap_or(opp);
                let Ok(mut tx) = self.pool.begin().await else { return };
                let row = sqlx::query(
                    "SELECT `wins`, `losses`, `data`, `state` FROM `runs` \
                     WHERE `id` = ? AND `user` = ? AND `kind` IN ('sealed', 'draft') AND `state` = 'active'",
                )
                .bind(run_id)
                .bind(&key)
                .fetch_optional(&mut *tx)
                .await
                .ok()
                .flatten();
                if let Some(r) = row {
                    let prev_wins = r.try_get::<i64, _>(0).unwrap_or(0).max(0);
                    let prev_losses = r.try_get::<i64, _>(1).unwrap_or(0).max(0);
                    let wins = prev_wins as u32 + u32::from(won);
                    let losses = prev_losses as u32 + u32::from(!won);
                    let raw_data = r.try_get::<String, _>(2).unwrap_or_default();
                    let mut rd: LimitedRunData = serde_json::from_str(&raw_data).unwrap_or_else(|_| LimitedRunData {
                        kind: "draft".into(),
                        shape: "classic".into(),
                        set_code: String::new(),
                        set_name: String::new(),
                        phase: "play".into(),
                        round: 1,
                        pick: 0,
                        current_pack: Vec::new(),
                        unopened: Vec::new(),
                        pool: Vec::new(),
                        added: Vec::new(),
                        deck: json!([]),
                        cards_kept: false,
                        cube: false,
                    });
                    let shape = if rd.shape.is_empty() { "classic" } else { rd.shape.as_str() };
                    let (new_state, ended) = if shape == "league" {
                        if wins + losses >= LIMITED_LEAGUE_GAMES {
                            (if wins >= 3 { "won" } else { "lost" }, Some(now))
                        } else {
                            ("active", None)
                        }
                    } else if wins >= limited_max_wins(shape) {
                        ("won", Some(now))
                    } else if losses >= limited_max_losses(shape) {
                        ("lost", Some(now))
                    } else {
                        ("active", None)
                    };
                    if new_state != "active" {
                        rd.phase = new_state.into();
                    }
                    let updated = sqlx::query(
                        "UPDATE `runs` SET `wins` = ?, `losses` = ?, `state` = ?, `ended` = ?, `data` = ? \
                         WHERE `id` = ? AND `user` = ? AND `state` = 'active' AND `wins` = ? AND `losses` = ?",
                    )
                    .bind(wins as i64)
                    .bind(losses as i64)
                    .bind(new_state)
                    .bind(ended)
                    .bind(serde_json::to_string(&rd).unwrap_or_default())
                    .bind(run_id)
                    .bind(&key)
                    .bind(prev_wins)
                    .bind(prev_losses)
                    .execute(&mut *tx)
                    .await
                    .map(|r| r.rows_affected() == 1)
                    .unwrap_or(false);
                    if updated && new_state != "active" {
                        let reward = limited_reward(&rd.kind, shape, wins);
                        self.grant_coins_xp_tx(&mut tx, &key, reward, 0).await;
                    }
                }
                let _ = tx.commit().await;
            }
            "puzzle" => {
                if !won {
                    return;
                }
                let pz_id = opp.strip_prefix("puzzle:").unwrap_or(opp);
                if pz_id.starts_with("custom:") {
                    return;
                }
                let Ok(mut tx) = self.pool.begin().await else { return };
                let existing = sqlx::query(
                    "SELECT `attempts`, `solved_at`, `stars` FROM `puzzle_results` WHERE `user` = ? AND `puzzle` = ?",
                )
                .bind(&key)
                .bind(pz_id)
                .fetch_optional(&mut *tx)
                .await
                .ok()
                .flatten();
                let (attempts, old_stars) = match existing {
                    Some(r) => (r.try_get::<i64, _>(0).unwrap_or(1).max(1), r.try_get::<i64, _>(2).unwrap_or(0)),
                    None => (1, 0),
                };
                let stars = if attempts <= 1 {
                    3
                } else if attempts <= 3 {
                    2
                } else {
                    1
                };
                let inserted_new = sqlx::query(
                    "INSERT OR IGNORE INTO `puzzle_results` (`user`, `puzzle`, `attempts`, `solved_at`, `stars`) \
                     VALUES (?, ?, ?, ?, ?)",
                )
                .bind(&key)
                .bind(pz_id)
                .bind(attempts)
                .bind(now)
                .bind(stars.max(old_stars))
                .execute(&mut *tx)
                .await
                .map(|r| r.rows_affected() == 1)
                .unwrap_or(false);
                let first_solve = if inserted_new {
                    true
                } else {
                    let claimed = sqlx::query(
                        "UPDATE `puzzle_results` SET `solved_at` = ?, `stars` = MAX(`stars`, ?) \
                         WHERE `user` = ? AND `puzzle` = ? AND `solved_at` IS NULL",
                    )
                    .bind(now)
                    .bind(stars.max(old_stars))
                    .bind(&key)
                    .bind(pz_id)
                    .execute(&mut *tx)
                    .await
                    .map(|r| r.rows_affected() == 1)
                    .unwrap_or(false);
                    if !claimed {
                        let _ = sqlx::query(
                            "UPDATE `puzzle_results` SET `stars` = MAX(`stars`, ?) WHERE `user` = ? AND `puzzle` = ?",
                        )
                        .bind(stars.max(old_stars))
                        .bind(&key)
                        .bind(pz_id)
                        .execute(&mut *tx)
                        .await;
                    }
                    claimed
                };
                if let Some(_day) = pz_id.strip_prefix("daily:") {
                    if first_solve {
                        self.grant_coins_xp_tx(&mut tx, &key, DAILY_PUZZLE_COINS, DAILY_PUZZLE_XP).await;
                    }
                } else if first_solve {
                    self.grant_coins_xp_tx(&mut tx, &key, PUZZLE_FIRST_SOLVE_COINS, PUZZLE_FIRST_SOLVE_XP).await;
                    self.add_stat_tx(&mut tx, &key, "puzzles_solved", 1).await;
                }
                let _ = tx.commit().await;
                if let Some(day) = pz_id.strip_prefix("daily:") {
                    self.record_solo_score("daily-puzzle", day, &key, Some(attempts), Some(0), true, now).await;
                } else {
                    let board = pz_id.strip_prefix("mined:").unwrap_or(pz_id);
                    self.record_solo_score("puzzle", board, &key, Some(attempts), Some(stars), true, now).await;
                }
            }
            "challenge" => {
                if !won {
                    return;
                }
                let week = opp.strip_prefix("challenge:").unwrap_or(opp);
                let Ok(mut tx) = self.pool.begin().await else { return };
                let prev = sqlx::query(
                    "SELECT `attempts`, `best_turns` FROM `challenge_results` WHERE `user` = ? AND `week` = ?",
                )
                .bind(&key)
                .bind(week)
                .fetch_optional(&mut *tx)
                .await
                .ok()
                .flatten();
                let (attempts, prev_turns) = match prev {
                    Some(r) => {
                        (r.try_get::<i64, _>(0).unwrap_or(1).max(1), r.try_get::<Option<i64>, _>(1).ok().flatten())
                    }
                    None => (1, None),
                };
                let t = turns.max(1) as i64;
                let best_turns = prev_turns.map_or(t, |p| p.min(t));
                let inserted_new = sqlx::query(
                    "INSERT OR IGNORE INTO `challenge_results` (`user`, `week`, `attempts`, `won`, `best_turns`, `best_life`, `at`) \
                     VALUES (?, ?, ?, 1, ?, NULL, ?)",
                )
                .bind(&key)
                .bind(week)
                .bind(attempts)
                .bind(best_turns)
                .bind(now)
                .execute(&mut *tx)
                .await
                .map(|r| r.rows_affected() == 1)
                .unwrap_or(false);
                let first_win = if inserted_new {
                    true
                } else {
                    let claimed = sqlx::query(
                        "UPDATE `challenge_results` SET `won` = 1, \
                         `best_turns` = CASE WHEN `best_turns` IS NULL OR ? < `best_turns` THEN ? ELSE `best_turns` END, \
                         `at` = ? WHERE `user` = ? AND `week` = ? AND `won` = 0",
                    )
                    .bind(best_turns)
                    .bind(best_turns)
                    .bind(now)
                    .bind(&key)
                    .bind(week)
                    .execute(&mut *tx)
                    .await
                    .map(|r| r.rows_affected() == 1)
                    .unwrap_or(false);
                    if !claimed {
                        let _ = sqlx::query(
                            "UPDATE `challenge_results` SET \
                             `best_turns` = CASE WHEN `best_turns` IS NULL OR ? < `best_turns` THEN ? ELSE `best_turns` END, \
                             `at` = ? WHERE `user` = ? AND `week` = ?",
                        )
                        .bind(best_turns)
                        .bind(best_turns)
                        .bind(now)
                        .bind(&key)
                        .bind(week)
                        .execute(&mut *tx)
                        .await;
                    }
                    claimed
                };
                if first_win {
                    self.grant_coins_xp_tx(&mut tx, &key, CHALLENGE_FIRST_WIN_COINS, CHALLENGE_FIRST_WIN_XP).await;
                }
                let _ = tx.commit().await;
                self.record_solo_score("weekly-challenge", week, &key, Some(best_turns), None, true, now).await;
            }
            "horde" => {
                let horde_id = opp.strip_prefix("horde:").unwrap_or(opp);
                // Prefer completed Horde turns from the host summary instead of total game turns (#713).
                let horde_turns = summary.get("hordeTurns").and_then(Value::as_i64).unwrap_or(turns as i64).max(0);
                let challenge_won = summary.get("challengeWon").and_then(Value::as_bool).unwrap_or(false);
                let effective_won = won || challenge_won;
                let life_at_end = summary
                    .get("players")
                    .and_then(Value::as_array)
                    .and_then(|arr| arr.first())
                    .and_then(|p| p.get("life"))
                    .and_then(Value::as_i64)
                    .map(|l| l.max(0));
                self.record_solo_score("horde", horde_id, &key, Some(horde_turns), life_at_end, false, now).await;
                let mut bonus_coins = 0i64;
                let mut bonus_xp = 0i64;
                if effective_won {
                    let stat = format!("horde_{horde_id}");
                    if let Ok(mut tx) = self.pool.begin().await {
                        let first = self.claim_first_win_stat_tx(&mut tx, &key, &stat).await;
                        self.add_stat_tx(&mut tx, &key, "horde_wins", 1).await;
                        if first {
                            bonus_coins = HORDE_FIRST_WIN_COINS;
                            bonus_xp = HORDE_FIRST_WIN_XP;
                            self.grant_coins_xp_tx(&mut tx, &key, bonus_coins, bonus_xp).await;
                        }
                        let _ = tx.commit().await;
                    }
                }
                if let Some(game_key) = summary.get("gameKey").and_then(Value::as_str).filter(|s| !s.is_empty()) {
                    let horde_entry = data.find_horde(horde_id);
                    let title =
                        horde_entry.and_then(|h| h.get("name")).and_then(Value::as_str).unwrap_or(horde_id).to_string();
                    let horde_goal = summary
                        .get("hordeGoal")
                        .and_then(Value::as_i64)
                        .or_else(|| horde_entry.and_then(|h| h.get("survive")).and_then(Value::as_i64))
                        .unwrap_or(8);
                    let player_died = summary.get("playerDied").and_then(Value::as_bool).unwrap_or(false);
                    let line = if effective_won && player_died && horde_goal > 0 {
                        format!("You survived {horde_turns} of the horde's turns (goal: {horde_goal}).")
                    } else if effective_won {
                        let life = life_at_end.unwrap_or(0);
                        format!("You lived through the horde with {life} life left.")
                    } else {
                        let noun = if horde_turns == 1 { "turn" } else { "turns" };
                        format!("The horde got you after {horde_turns} of its {noun}.")
                    };
                    self.enrich_horde_game_result(
                        &key,
                        game_key,
                        horde_id,
                        &title,
                        effective_won,
                        &line,
                        bonus_coins,
                        bonus_xp,
                    )
                    .await;
                }
            }
            "archenemy" if won => {
                let enc_id = opp.strip_prefix("archenemy:").unwrap_or(opp);
                let stat = format!("archenemy_{enc_id}");
                let Ok(mut tx) = self.pool.begin().await else { return };
                let first = self.claim_first_win_stat_tx(&mut tx, &key, &stat).await;
                self.add_stat_tx(&mut tx, &key, "archenemy_wins", 1).await;
                if first {
                    self.grant_coins_xp_tx(&mut tx, &key, ARCHENEMY_FIRST_WIN_COINS, ARCHENEMY_FIRST_WIN_XP).await;
                }
                let _ = tx.commit().await;
            }
            "thg" if won => {
                let pair_id = opp.strip_prefix("thg:").unwrap_or(opp);
                let stat = format!("thg_{pair_id}");
                let Ok(mut tx) = self.pool.begin().await else { return };
                let first = self.claim_first_win_stat_tx(&mut tx, &key, &stat).await;
                self.add_stat_tx(&mut tx, &key, "thg_wins", 1).await;
                if first {
                    self.grant_coins_xp_tx(&mut tx, &key, THG_FIRST_WIN_COINS, THG_FIRST_WIN_XP).await;
                }
                let _ = tx.commit().await;
            }
            _ => {}
        }
    }

    #[allow(clippy::too_many_arguments)]
    async fn enrich_horde_game_result(
        &self,
        key: &str,
        game_key: &str,
        horde_id: &str,
        title: &str,
        won: bool,
        line: &str,
        bonus_coins: i64,
        bonus_xp: i64,
    ) {
        let existing: Option<String> =
            sqlx::query_scalar("SELECT `details` FROM `progress_games` WHERE `game_key` = ? AND `user` = ?")
                .bind(game_key)
                .bind(key)
                .fetch_optional(&self.pool)
                .await
                .ok()
                .flatten();
        let Some(raw) = existing else { return };
        let Ok(mut details) = serde_json::from_str::<Value>(&raw) else { return };
        if let Some(obj) = details.as_object_mut() {
            obj.insert("won".into(), json!(won));
            if bonus_coins > 0 {
                let prev = obj.get("coins").and_then(Value::as_i64).unwrap_or(0);
                obj.insert("coins".into(), json!(prev + bonus_coins));
            }
            if bonus_xp > 0 {
                let prev = obj.get("xp").and_then(Value::as_i64).unwrap_or(0);
                obj.insert("xp".into(), json!(prev + bonus_xp));
            }
            obj.insert(
                "mode".into(),
                json!({
                    "kind": "horde",
                    "title": title,
                    "ref": horde_id,
                    "lines": [line],
                    "coins": bonus_coins,
                    "xp": bonus_xp,
                    "stars": 0,
                    "trial": false,
                    "cosmetics": [],
                }),
            );
        }
        let _ = sqlx::query("UPDATE `progress_games` SET `details` = ?, `won` = ? WHERE `game_key` = ? AND `user` = ?")
            .bind(details.to_string())
            .bind(i64::from(won))
            .bind(game_key)
            .bind(key)
            .execute(&self.pool)
            .await;
    }

    async fn career_secret(&self) -> Result<String, Outcome> {
        let existing: Option<String> = sqlx::query_scalar("SELECT `value` FROM `meta` WHERE `key` = 'secret'")
            .fetch_optional(&self.pool)
            .await
            .ok()
            .flatten();
        if let Some(s) = existing {
            return Ok(s);
        }
        let mut bytes = [0u8; 32];
        getrandom::getrandom(&mut bytes)
            .map_err(|_| Outcome::error(INTERNAL_ERROR, "Could not generate Career secret"))?;
        let generated = bytes.iter().map(|b| format!("{b:02x}")).collect::<String>();
        let _ = sqlx::query("INSERT OR IGNORE INTO `meta` (`key`, `value`) VALUES ('secret', ?)")
            .bind(&generated)
            .execute(&self.pool)
            .await;
        sqlx::query_scalar("SELECT `value` FROM `meta` WHERE `key` = 'secret'")
            .fetch_one(&self.pool)
            .await
            .map_err(|e| Outcome::error(INTERNAL_ERROR, format!("Could not read Career secret: {e}")))
    }

    async fn rpc_career_export(&self, user: &str) -> Outcome {
        let key = user_key(user);
        let has_profile: Option<i64> = sqlx::query_scalar("SELECT 1 FROM `profile` WHERE `user` = ?")
            .bind(&key)
            .fetch_optional(&self.pool)
            .await
            .ok()
            .flatten();
        if has_profile.is_none() {
            return Outcome::error(INVALID_PARAMS, "There's no Career to export.");
        }
        let secret = match self.career_secret().await {
            Ok(s) => s,
            Err(e) => return e,
        };
        let (_, profile) = self.profile_json(user).await;
        let level_paid: i64 = sqlx::query_scalar("SELECT `level_paid` FROM `profile` WHERE `user` = ?")
            .bind(&key)
            .fetch_optional(&self.pool)
            .await
            .ok()
            .flatten()
            .unwrap_or(1);
        let card_rows =
            sqlx::query("SELECT `set_code`, `card_number`, `name`, `rarity`, `count` FROM `cards` WHERE `user` = ?")
                .bind(&key)
                .fetch_all(&self.pool)
                .await
                .unwrap_or_default();
        let cards: Vec<Value> = card_rows
            .iter()
            .map(|r| {
                json!({
                    "setCode": r.try_get::<String, _>(0).unwrap_or_default(),
                    "cardNumber": r.try_get::<String, _>(1).unwrap_or_default(),
                    "name": r.try_get::<String, _>(2).unwrap_or_default(),
                    "rarity": r.try_get::<String, _>(3).unwrap_or_default(),
                    "count": r.try_get::<i64, _>(4).unwrap_or(0),
                })
            })
            .collect();
        let payout_rows = sqlx::query(
            "SELECT `match_key`, `at`, `opponent`, `won`, `coins`, `xp`, `note` FROM `payouts` WHERE `user` = ?",
        )
        .bind(&key)
        .fetch_all(&self.pool)
        .await
        .unwrap_or_default();
        let payouts: Vec<Value> = payout_rows
            .iter()
            .map(|r| {
                json!({
                    "matchKey": r.try_get::<String, _>(0).unwrap_or_default(),
                    "at": r.try_get::<i64, _>(1).unwrap_or(0),
                    "opponent": r.try_get::<String, _>(2).unwrap_or_default(),
                    "won": r.try_get::<i64, _>(3).unwrap_or(0) != 0,
                    "coins": r.try_get::<i64, _>(4).unwrap_or(0),
                    "xp": r.try_get::<i64, _>(5).unwrap_or(0),
                    "note": r.try_get::<Option<String>, _>(6).ok().flatten(),
                })
            })
            .collect();
        let stat_rows = sqlx::query("SELECT `counter`, `value` FROM `stats` WHERE `user` = ?")
            .bind(&key)
            .fetch_all(&self.pool)
            .await
            .unwrap_or_default();
        let mut stats = serde_json::Map::new();
        for r in stat_rows {
            stats.insert(r.try_get::<String, _>(0).unwrap_or_default(), json!(r.try_get::<i64, _>(1).unwrap_or(0)));
        }
        let ach_rows = sqlx::query("SELECT `id`, `at` FROM `achievements` WHERE `user` = ?")
            .bind(&key)
            .fetch_all(&self.pool)
            .await
            .unwrap_or_default();
        let mut achievements = serde_json::Map::new();
        for r in ach_rows {
            achievements
                .insert(r.try_get::<String, _>(0).unwrap_or_default(), json!(r.try_get::<i64, _>(1).unwrap_or(0)));
        }
        let unlock_rows = sqlx::query("SELECT `kind`, `item` FROM `unlocks` WHERE `user` = ?")
            .bind(&key)
            .fetch_all(&self.pool)
            .await
            .unwrap_or_default();
        let unlocks: Vec<Value> = unlock_rows
            .iter()
            .map(|r| {
                json!([r.try_get::<String, _>(0).unwrap_or_default(), r.try_get::<String, _>(1).unwrap_or_default()])
            })
            .collect();
        let style_rows = sqlx::query("SELECT `card`, `item` FROM `card_styles` WHERE `user` = ?")
            .bind(&key)
            .fetch_all(&self.pool)
            .await
            .unwrap_or_default();
        let mut card_styles = serde_json::Map::new();
        for r in style_rows {
            card_styles.insert(
                r.try_get::<String, _>(0).unwrap_or_default(),
                json!(r.try_get::<String, _>(1).unwrap_or_default()),
            );
        }
        let deck_rows = sqlx::query(
            "SELECT `id`, `name`, `deck`, `source`, `active`, `updated`, `format` FROM `career_decks` WHERE `user` = ?",
        )
        .bind(&key)
        .fetch_all(&self.pool)
        .await
        .unwrap_or_default();
        let saved_decks: Vec<Value> = deck_rows
            .iter()
            .map(|r| {
                let raw = r.try_get::<String, _>(2).unwrap_or_else(|_| "{}".into());
                json!({
                    "id": r.try_get::<String, _>(0).unwrap_or_default(),
                    "name": r.try_get::<String, _>(1).unwrap_or_default(),
                    "deck": serde_json::from_str::<Value>(&raw).unwrap_or_else(|_| json!({})),
                    "source": r.try_get::<Option<String>, _>(3).ok().flatten(),
                    "active": r.try_get::<i64, _>(4).unwrap_or(0) != 0,
                    "updated": r.try_get::<i64, _>(5).unwrap_or(0),
                    "format": r.try_get::<String, _>(6).unwrap_or_else(|_| "Constructed - Freeform".into()),
                })
            })
            .collect();
        let exported_at = now_ms();
        let payload = json!({
            "user": user,
            "exportedAt": exported_at,
            "profile": profile,
            "cards": cards,
            "payouts": payouts,
            "stats": stats,
            "achievements": achievements,
            "unlocks": unlocks,
            "levelPaid": level_paid,
            "cardStyles": card_styles,
            "savedDecks": saved_decks,
        });
        let body = base64_encode(serde_json::to_string(&payload).unwrap_or_else(|_| "{}".into()).as_bytes());
        let sig = sign_career_export(&body, &secret);
        Outcome::Result(Value::String(format!("career1.{body}.{sig}")))
    }

    async fn rpc_career_import(&self, user: &str, params: &[Value]) -> Outcome {
        let key = user_key(user);
        let existing_starter: Option<String> = sqlx::query_scalar("SELECT `starter` FROM `profile` WHERE `user` = ?")
            .bind(&key)
            .fetch_optional(&self.pool)
            .await
            .ok()
            .flatten();
        if existing_starter.is_some() {
            return Outcome::error(
                INVALID_PARAMS,
                "You already have a Career; a Career file only brings one back to an account without one.",
            );
        }
        let raw = params.first().and_then(Value::as_str).unwrap_or("").trim();
        let parts: Vec<&str> = raw.split('.').collect();
        if parts.len() != 3 || parts[0] != "career1" {
            return Outcome::error(INVALID_PARAMS, "That isn't a Career file.");
        }
        let secret = match self.career_secret().await {
            Ok(s) => s,
            Err(e) => return e,
        };
        let expected = sign_career_export(parts[1], &secret);
        if !ct_eq(expected.as_bytes(), parts[2].as_bytes()) {
            return Outcome::error(INVALID_PARAMS, "That Career file wasn't made by this server, or it was changed.");
        }
        let Some(decoded) = base64_decode(parts[1]) else {
            return Outcome::error(INVALID_PARAMS, "That Career file can't be read.");
        };
        let Ok(file) = serde_json::from_slice::<Value>(&decoded) else {
            return Outcome::error(INVALID_PARAMS, "That Career file can't be read.");
        };
        let file_user = file.get("user").and_then(Value::as_str).unwrap_or("");
        let Some(profile) = file.get("profile").filter(|v| v.is_object()) else {
            return Outcome::error(INVALID_PARAMS, "That Career file can't be read.");
        };
        if !file_user.eq_ignore_ascii_case(user) {
            return Outcome::error(INVALID_PARAMS, "That Career file belongs to another account.");
        }
        let exported_at = file.get("exportedAt").and_then(Value::as_i64).unwrap_or_else(now_ms);
        let starter = profile.get("starter").and_then(Value::as_str).unwrap_or("");
        let coins = profile.get("coins").and_then(Value::as_i64).unwrap_or(0);
        let created = profile.get("created").and_then(Value::as_i64).unwrap_or(exported_at);
        let xp = profile.get("xp").and_then(Value::as_i64).unwrap_or(0);
        let wins = profile.get("wins").and_then(Value::as_i64).unwrap_or(0);
        let losses = profile.get("losses").and_then(Value::as_i64).unwrap_or(0);
        let wc = profile.get("wildcards");
        let wc_c = wc.and_then(|w| w.get("common")).and_then(Value::as_i64).unwrap_or(0);
        let wc_u = wc.and_then(|w| w.get("uncommon")).and_then(Value::as_i64).unwrap_or(0);
        let wc_r = wc.and_then(|w| w.get("rare")).and_then(Value::as_i64).unwrap_or(0);
        let wc_m = wc.and_then(|w| w.get("mythic")).and_then(Value::as_i64).unwrap_or(0);
        let pack_tokens = profile.get("packTokens").and_then(Value::as_i64).unwrap_or(0);
        let capsule_tokens = profile.get("capsuleTokens").and_then(Value::as_i64).unwrap_or(0);
        let show_progress = i64::from(profile.get("showProgress").and_then(Value::as_bool).unwrap_or(true));
        let quest_pref = profile.get("questPref").and_then(Value::as_str).unwrap_or("any");
        let level_paid = file
            .get("levelPaid")
            .and_then(Value::as_i64)
            .filter(|&v| v > 0)
            .unwrap_or_else(|| crate::career::xp_into_level(xp).0);

        let Ok(mut tx) = self.pool.begin().await else {
            return Outcome::error(INTERNAL_ERROR, "Could not start Career import transaction");
        };
        if sqlx::query(
            "INSERT INTO `profile` (`user`, `created`, `starter`, `coins`, `xp`, `wins`, `losses`, `wc_common`, \
             `wc_uncommon`, `wc_rare`, `wc_mythic`, `pack_tokens`, `level_paid`, `show_progress`, `capsule_tokens`, `quest_pref`) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&key)
        .bind(created)
        .bind(starter)
        .bind(coins)
        .bind(xp)
        .bind(wins)
        .bind(losses)
        .bind(wc_c)
        .bind(wc_u)
        .bind(wc_r)
        .bind(wc_m)
        .bind(pack_tokens)
        .bind(level_paid)
        .bind(show_progress)
        .bind(capsule_tokens)
        .bind(quest_pref)
        .execute(&mut *tx)
        .await
        .is_err()
        {
            return Outcome::error(INVALID_PARAMS, "A Career already exists for this account.");
        }
        if let Some(cards) = file.get("cards").and_then(Value::as_array) {
            for c in cards {
                let sc = c.get("setCode").and_then(Value::as_str).unwrap_or("");
                let cn = c.get("cardNumber").and_then(Value::as_str).unwrap_or("");
                let name = c.get("name").and_then(Value::as_str).unwrap_or("");
                let rarity = c.get("rarity").and_then(Value::as_str).unwrap_or("common");
                let count = c.get("count").and_then(Value::as_i64).unwrap_or(0);
                if count > 0 && !name.is_empty() {
                    let _ = sqlx::query(
                        "INSERT OR REPLACE INTO `cards` (`user`, `set_code`, `card_number`, `name`, `rarity`, `count`) VALUES (?, ?, ?, ?, ?, ?)",
                    )
                    .bind(&key)
                    .bind(sc)
                    .bind(cn)
                    .bind(name)
                    .bind(rarity)
                    .bind(count)
                    .execute(&mut *tx)
                    .await;
                }
            }
        }
        if let Some(payouts) = file.get("payouts").and_then(Value::as_array) {
            for p in payouts {
                let mk = p.get("matchKey").and_then(Value::as_str).unwrap_or("");
                if mk.is_empty() {
                    continue;
                }
                let _ = sqlx::query(
                    "INSERT OR IGNORE INTO `payouts` (`match_key`, `user`, `at`, `opponent`, `won`, `coins`, `xp`, `note`) VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
                )
                .bind(mk)
                .bind(&key)
                .bind(p.get("at").and_then(Value::as_i64).unwrap_or(exported_at))
                .bind(p.get("opponent").and_then(Value::as_str).unwrap_or(""))
                .bind(i64::from(p.get("won").and_then(Value::as_bool).unwrap_or(false)))
                .bind(p.get("coins").and_then(Value::as_i64).unwrap_or(0))
                .bind(p.get("xp").and_then(Value::as_i64).unwrap_or(0))
                .bind(p.get("note").and_then(Value::as_str))
                .execute(&mut *tx)
                .await;
            }
        }
        if let Some(stats) = file.get("stats").and_then(Value::as_object) {
            for (k, v) in stats {
                let _ = sqlx::query("INSERT OR REPLACE INTO `stats` (`user`, `counter`, `value`) VALUES (?, ?, ?)")
                    .bind(&key)
                    .bind(k)
                    .bind(v.as_i64().unwrap_or(0))
                    .execute(&mut *tx)
                    .await;
            }
        }
        if let Some(achs) = file.get("achievements").and_then(Value::as_object) {
            for (k, v) in achs {
                let _ = sqlx::query("INSERT OR IGNORE INTO `achievements` (`user`, `id`, `at`) VALUES (?, ?, ?)")
                    .bind(&key)
                    .bind(k)
                    .bind(v.as_i64().unwrap_or(exported_at))
                    .execute(&mut *tx)
                    .await;
            }
        }
        if let Some(unlocks) = file.get("unlocks").and_then(Value::as_array) {
            for u in unlocks {
                if let (Some(kind), Some(item)) = (u.get(0).and_then(Value::as_str), u.get(1).and_then(Value::as_str)) {
                    let _ = sqlx::query(
                        "INSERT OR IGNORE INTO `unlocks` (`user`, `kind`, `item`, `at`) VALUES (?, ?, ?, ?)",
                    )
                    .bind(&key)
                    .bind(kind)
                    .bind(item)
                    .bind(exported_at)
                    .execute(&mut *tx)
                    .await;
                }
            }
        }
        if let Some(styles) = file.get("cardStyles").and_then(Value::as_object) {
            for (card, item) in styles {
                if let Some(it) = item.as_str() {
                    let _ =
                        sqlx::query("INSERT OR REPLACE INTO `card_styles` (`user`, `card`, `item`) VALUES (?, ?, ?)")
                            .bind(&key)
                            .bind(card)
                            .bind(it)
                            .execute(&mut *tx)
                            .await;
                }
            }
        }
        if let Some(decks) = file.get("savedDecks").and_then(Value::as_array) {
            for d in decks {
                let id = d.get("id").and_then(Value::as_str).unwrap_or("");
                if id.is_empty() {
                    continue;
                }
                let deck_str =
                    serde_json::to_string(d.get("deck").unwrap_or(&json!({}))).unwrap_or_else(|_| "{}".into());
                let _ = sqlx::query(
                    "INSERT OR REPLACE INTO `career_decks` (`user`, `id`, `name`, `deck`, `source`, `active`, `updated`, `format`) VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
                )
                .bind(&key)
                .bind(id)
                .bind(d.get("name").and_then(Value::as_str).unwrap_or("Deck"))
                .bind(deck_str)
                .bind(d.get("source").and_then(Value::as_str))
                .bind(i64::from(d.get("active").and_then(Value::as_bool).unwrap_or(false)))
                .bind(d.get("updated").and_then(Value::as_i64).unwrap_or(exported_at))
                .bind(d.get("format").and_then(Value::as_str).unwrap_or("Constructed - Freeform"))
                .execute(&mut *tx)
                .await;
            }
        }
        if tx.commit().await.is_err() {
            return Outcome::error(INTERNAL_ERROR, "Could not commit Career import");
        }
        let (_, prof) = self.profile_json(user).await;
        Outcome::Result(prof)
    }

    async fn rpc_career_masteries(&self, user: &str, params: &[Value]) -> Outcome {
        let requested = params.first().and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty());
        let who = requested.unwrap_or(user);
        let key = user_key(who);
        let show_row: Option<i64> = sqlx::query_scalar("SELECT `show_progress` FROM `profile` WHERE `user` = ?")
            .bind(&key)
            .fetch_optional(&self.pool)
            .await
            .ok()
            .flatten();
        let Some(show_flag) = show_row else {
            return Outcome::Result(json!([]));
        };
        if !who.eq_ignore_ascii_case(user) && show_flag == 0 {
            return Outcome::Result(json!([]));
        }
        let stat_rows = sqlx::query("SELECT `counter`, `value` FROM `stats` WHERE `user` = ?")
            .bind(&key)
            .fetch_all(&self.pool)
            .await
            .unwrap_or_default();
        let mut stats: HashMap<String, i64> = HashMap::new();
        for r in stat_rows {
            stats.insert(r.try_get::<String, _>(0).unwrap_or_default(), r.try_get::<i64, _>(1).unwrap_or(0));
        }
        let data = self.content();
        let rank_games: Vec<i64> = data
            .rewards
            .get("masteryRankGames")
            .and_then(Value::as_array)
            .map(|arr| arr.iter().filter_map(Value::as_i64).collect())
            .filter(|v: &Vec<i64>| !v.is_empty())
            .unwrap_or_else(|| vec![3, 8, 15, 25, 40, 60, 85, 115, 150, 200]);
        let mut tracks: Vec<String> = Vec::new();
        for color in ["W", "U", "B", "R", "G", "multicolor", "colorless"] {
            tracks.push(format!("color_{color}"));
        }
        for format in MASTERY_FORMATS {
            tracks.push(format!("format_{format}"));
        }
        for mode in MASTERY_MODES {
            tracks.push(format!("mode_{mode}"));
        }
        let out: Vec<Value> = tracks
            .into_iter()
            .map(|track| {
                let kind = if track.starts_with("color_") {
                    "color"
                } else if track.starts_with("mode_") {
                    "mode"
                } else {
                    "format"
                };
                let games = stats.get(&format!("games_{track}")).copied().unwrap_or(0);
                let mut rank = 0usize;
                while rank < rank_games.len() && games >= rank_games[rank] {
                    rank += 1;
                }
                let next_at = if rank < rank_games.len() { rank_games[rank] } else { 0 };
                json!({
                    "track": track,
                    "kind": kind,
                    "games": games,
                    "rank": rank,
                    "maxRank": rank_games.len(),
                    "nextAt": next_at,
                })
            })
            .collect();
        Outcome::Result(Value::Array(out))
    }

    async fn rpc_career_hall(&self, user: &str) -> Outcome {
        let key = user_key(user);
        let data = self.content();
        let earned_rows = sqlx::query("SELECT `id`, `at` FROM `achievements` WHERE `user` = ?")
            .bind(&key)
            .fetch_all(&self.pool)
            .await
            .unwrap_or_default();
        let mut earned: HashMap<String, i64> = HashMap::new();
        for r in earned_rows {
            earned.insert(r.try_get::<String, _>(0).unwrap_or_default(), r.try_get::<i64, _>(1).unwrap_or(0));
        }
        let count_rows = sqlx::query("SELECT `id`, COUNT(*) FROM `achievements` GROUP BY `id`")
            .fetch_all(&self.pool)
            .await
            .unwrap_or_default();
        let mut counts: HashMap<String, i64> = HashMap::new();
        for r in count_rows {
            counts.insert(r.try_get::<String, _>(0).unwrap_or_default(), r.try_get::<i64, _>(1).unwrap_or(0));
        }
        let stat_rows = sqlx::query("SELECT `counter`, `value` FROM `stats` WHERE `user` = ?")
            .bind(&key)
            .fetch_all(&self.pool)
            .await
            .unwrap_or_default();
        let mut totals: HashMap<String, i64> = HashMap::new();
        for r in stat_rows {
            totals.insert(r.try_get::<String, _>(0).unwrap_or_default(), r.try_get::<i64, _>(1).unwrap_or(0));
        }
        let prof_row = sqlx::query("SELECT `wins`, `xp` FROM `profile` WHERE `user` = ?")
            .bind(&key)
            .fetch_optional(&self.pool)
            .await
            .ok()
            .flatten();
        if let Some(r) = prof_row {
            totals.entry("wins".into()).or_insert_with(|| r.try_get::<i64, _>(0).unwrap_or(0));
            let xp = r.try_get::<i64, _>(1).unwrap_or(0);
            totals.insert("level".into(), crate::career::xp_into_level(xp).0);
        }
        let players: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM `profile`")
            .fetch_optional(&self.pool)
            .await
            .ok()
            .flatten()
            .unwrap_or(0);
        let mut achievements: Vec<Value> = Vec::new();
        let mut recent: Vec<Value> = Vec::new();
        let mut points = 0i64;
        for tmpl in &data.achievements {
            let counter = tmpl.get("counter").and_then(Value::as_str).unwrap_or("");
            let value = totals.get(counter).copied().unwrap_or(0);
            let Some(mut view) = crate::career::achievement(tmpl, &earned, value) else { continue };
            let id = tmpl.get("id").and_then(Value::as_str).unwrap_or("");
            if let Some(tiers) = view.get_mut("tiers").and_then(Value::as_array_mut) {
                if !tiers.is_empty() {
                    let mut first_holders = 0i64;
                    for (idx, tv) in tiers.iter_mut().enumerate() {
                        let tkey = format!("{id}:{}", idx + 1);
                        let h = counts.get(&tkey).copied().unwrap_or(0);
                        tv["holders"] = json!(h);
                        if idx == 0 {
                            first_holders = h;
                        }
                        if let Some(&at) = earned.get(&tkey) {
                            if let Some(mut one) = crate::career::achievement(tmpl, &earned, value) {
                                one["tier"] = json!(idx + 1);
                                one["at"] = json!(at);
                                one["target"] = tv["target"].clone();
                                if let Some(txt) = tv.get("text") {
                                    one["text"] = txt.clone();
                                }
                                recent.push(one);
                            }
                        }
                    }
                    view["holders"] = json!(first_holders);
                } else {
                    view["holders"] = json!(counts.get(id).copied().unwrap_or(0));
                    if view.get("achieved").and_then(Value::as_bool).unwrap_or(false) {
                        recent.push(view.clone());
                    }
                }
            }
            points += view.get("points").and_then(Value::as_i64).unwrap_or(0);
            achievements.push(view);
        }
        recent.sort_by(|a, b| {
            b.get("at").and_then(Value::as_i64).unwrap_or(0).cmp(&a.get("at").and_then(Value::as_i64).unwrap_or(0))
        });
        recent.truncate(8);
        Outcome::Result(json!({
            "achievements": achievements,
            "points": points,
            "rank": point_rank(points),
            "rankNames": POINT_RANKS,
            "rankPoints": POINT_RANK_STARTS,
            "recent": recent,
            "players": players,
        }))
    }

    async fn rpc_career_quest_tracker(&self, user: &str, _params: &[Value]) -> Outcome {
        let key = user_key(user);
        let data = self.content();
        let rows = sqlx::query("SELECT `quest`, `progress` FROM `quests` WHERE `user` = ? ORDER BY `slot`")
            .bind(&key)
            .fetch_all(&self.pool)
            .await
            .unwrap_or_default();
        let mut out = Vec::new();
        for r in rows {
            let qid = r.try_get::<String, _>(0).unwrap_or_default();
            let progress = r.try_get::<i64, _>(1).unwrap_or(0);
            let Some(tmpl) = data.quests.iter().find(|q| q.get("id").and_then(Value::as_str) == Some(qid.as_str()))
            else {
                continue;
            };
            let target = tmpl.get("target").and_then(Value::as_i64).unwrap_or(1);
            if progress >= target {
                continue;
            }
            out.push(json!({
                "text": tmpl.get("text").and_then(Value::as_str).unwrap_or(&qid),
                "before": progress,
                "now": progress,
                "target": target,
            }));
        }
        Outcome::Result(Value::Array(out))
    }

    async fn rpc_career_redeem_swarm_credits(&self, user: &str, params: &[Value]) -> Outcome {
        let worker_token = params.first().and_then(Value::as_str).unwrap_or("").trim();
        if worker_token.is_empty() {
            return Outcome::error(INVALID_PARAMS, "Enter your Mana@Home worker token.");
        }
        let secret = std::env::var("SWARM_BRIDGE_SECRET").unwrap_or_default();
        if secret.trim().is_empty() {
            return Outcome::error(INVALID_PARAMS, "Mana@Home credit redemption is not configured on this server.");
        }
        let base_url = std::env::var("MANA_COORDINATOR_URL")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "https://mana.deimos.studio".into());
        let url = format!("{}/api/v1/bridge/redeem", base_url.trim_end_matches('/'));
        let client = match reqwest::Client::builder().timeout(Duration::from_secs(15)).build() {
            Ok(c) => c,
            Err(e) => return Outcome::error(INTERNAL_ERROR, format!("Could not initialize HTTP client: {e}")),
        };
        let body = json!({"worker_token": worker_token, "playmat_user": user});
        let resp = match client
            .post(&url)
            .header("Content-Type", "application/json")
            .header("User-Agent", "playmat-server")
            .header("X-Swarm-Bridge-Secret", secret.trim())
            .body(body.to_string())
            .send()
            .await
        {
            Ok(r) => r,
            Err(e) => return Outcome::error(INVALID_PARAMS, format!("Could not reach Mana@Home coordinator: {e}")),
        };
        let status = resp.status();
        let text = resp.text().await.unwrap_or_default();
        let parsed: Value = serde_json::from_str(&text).unwrap_or_else(|_| json!({}));
        if !status.is_success() {
            let msg = parsed
                .get("error")
                .or_else(|| parsed.get("message"))
                .and_then(Value::as_str)
                .unwrap_or("Mana@Home coordinator rejected the redemption.");
            return Outcome::error(INVALID_PARAMS, msg);
        }
        let awarded = parsed
            .get("capsule_tokens_awarded")
            .or_else(|| parsed.get("capsuleTokensAwarded"))
            .and_then(Value::as_i64)
            .unwrap_or(0)
            .max(0);
        let credit_spent =
            parsed.get("credit_spent").or_else(|| parsed.get("creditSpent")).and_then(Value::as_i64).unwrap_or(0);
        let credit_remaining = parsed
            .get("credit_remaining")
            .or_else(|| parsed.get("creditRemaining"))
            .and_then(Value::as_i64)
            .unwrap_or(0);
        let key = user_key(user);
        self.ensure_profile(user).await;
        if awarded > 0 {
            let _ = sqlx::query("UPDATE `profile` SET `capsule_tokens` = `capsule_tokens` + ? WHERE `user` = ?")
                .bind(awarded)
                .bind(&key)
                .execute(&self.pool)
                .await;
            let _ = sqlx::query("INSERT INTO `token_log` (`user`, `at`, `amount`, `reason`) VALUES (?, ?, ?, ?)")
                .bind(&key)
                .bind(now_ms())
                .bind(awarded)
                .bind("swarm:redeem")
                .execute(&self.pool)
                .await;
        }
        let total_tokens: i64 = sqlx::query_scalar("SELECT `capsule_tokens` FROM `profile` WHERE `user` = ?")
            .bind(&key)
            .fetch_optional(&self.pool)
            .await
            .ok()
            .flatten()
            .unwrap_or(0);
        Outcome::Result(json!({
            "account": user,
            "capsuleTokensAwarded": awarded,
            "creditSpent": credit_spent,
            "creditRemaining": credit_remaining,
            "tokens": total_tokens,
        }))
    }

    async fn rpc_career_puzzles(&self, user: &str) -> Outcome {
        let key = user_key(user);
        let data = self.content();
        let rows =
            sqlx::query("SELECT `puzzle`, `attempts`, `stars`, `solved_at` FROM `puzzle_results` WHERE `user` = ?")
                .bind(&key)
                .fetch_all(&self.pool)
                .await
                .unwrap_or_default();
        let mut results: HashMap<String, (i64, i64, bool)> = HashMap::new();
        for r in rows {
            results.insert(
                r.try_get::<String, _>(0).unwrap_or_default(),
                (
                    r.try_get::<i64, _>(1).unwrap_or(0),
                    r.try_get::<i64, _>(2).unwrap_or(0),
                    r.try_get::<Option<i64>, _>(3).ok().flatten().is_some(),
                ),
            );
        }
        let mut prev_solved: HashMap<String, bool> = HashMap::new();
        let mut in_series: HashMap<String, usize> = HashMap::new();
        let mut list = Vec::new();
        for (idx, pz) in data.puzzles.iter().enumerate() {
            let mut v = pz.clone();
            let id = pz.get("id").and_then(Value::as_str).unwrap_or("");
            let series = pz.get("series").and_then(Value::as_str).unwrap_or("").to_string();
            let place = {
                let e = in_series.entry(series.clone()).or_insert(0);
                *e += 1;
                *e
            };
            let (attempts, stars, solved) = results.get(id).copied().unwrap_or((0, 0, false));
            let open = place <= if series.is_empty() { 3 } else { 1 }
                || prev_solved.get(&series).copied().unwrap_or(true)
                || solved;
            prev_solved.insert(series, solved);
            if let Some(obj) = v.as_object_mut() {
                obj.insert("number".into(), json!(idx + 1));
                obj.insert("attempts".into(), json!(attempts));
                obj.insert("stars".into(), json!(stars));
                obj.insert("solved".into(), json!(solved));
                obj.insert("open".into(), json!(open));
                obj.entry("objective".to_string()).or_insert_with(|| json!("win"));
            }
            list.push(v);
        }
        Outcome::Result(Value::Array(list))
    }

    async fn rpc_career_daily_puzzle(&self, user: &str) -> Outcome {
        let key = user_key(user);
        let data = self.content();
        let (day, _) = crate::career::utc_day_and_week(now_ms());
        let mut pz = data.daily_puzzle(&day).cloned().unwrap_or_else(
            || json!({"id": "daily-1", "name": "Daily Puzzle", "text": "Win this turn.", "objective": "win"}),
        );
        let row = sqlx::query(
            "SELECT `attempts`, `solved_at`, `stars` FROM `puzzle_results` WHERE `user` = ? AND `puzzle` = ?",
        )
        .bind(&key)
        .bind(format!("daily:{day}"))
        .fetch_optional(&self.pool)
        .await
        .ok()
        .flatten();
        let (attempts, solved) = match row {
            Some(r) => (r.try_get::<i64, _>(0).unwrap_or(0), r.try_get::<Option<i64>, _>(1).ok().flatten().is_some()),
            None => (0, false),
        };
        if let Some(obj) = pz.as_object_mut() {
            obj.insert("day".into(), json!(day));
            obj.insert("attempts".into(), json!(attempts));
            obj.insert("solved".into(), json!(solved));
            obj.entry("objective".to_string()).or_insert_with(|| json!("win"));
        }
        let mut solvers = 0i64;
        let mut tries = Value::Null;
        let mut seconds = Value::Null;
        if let Some(solo) = self.solo_pool() {
            solvers = sqlx::query_scalar(
                "SELECT COUNT(*) FROM `scores` WHERE `mode` = 'daily-puzzle' AND `board` = ? AND `v1` IS NOT NULL",
            )
            .bind(&day)
            .fetch_optional(&solo)
            .await
            .ok()
            .flatten()
            .unwrap_or(0);
            if let Ok(Some(sr)) = sqlx::query(
                "SELECT `v1`, `v2` FROM `scores` WHERE `mode` = 'daily-puzzle' AND `board` = ? AND `user` = ?",
            )
            .bind(&day)
            .bind(&key)
            .fetch_optional(&solo)
            .await
            {
                tries = sr.try_get::<Option<i64>, _>(0).ok().flatten().map(|n| json!(n)).unwrap_or(Value::Null);
                seconds = sr.try_get::<Option<i64>, _>(1).ok().flatten().map(|n| json!(n)).unwrap_or(Value::Null);
            }
        }
        Outcome::Result(json!({
            "date": day,
            "day": day,
            "puzzle": pz,
            "attempts": attempts,
            "solved": solved,
            "tries": tries,
            "seconds": seconds,
            "solvers": solvers,
        }))
    }

    async fn rpc_career_mined_puzzles(&self, user: &str) -> Outcome {
        let Some(solo) = self.solo_pool() else {
            return Outcome::Result(json!([]));
        };
        let key = user_key(user);
        let rows = sqlx::query(
            "SELECT `id`, `created`, `depth`, `source`, `puzzle` FROM `mined_puzzles` \
             ORDER BY `depth` DESC, `created` DESC LIMIT 100",
        )
        .fetch_all(&solo)
        .await
        .unwrap_or_default();
        let res_rows = sqlx::query(
            "SELECT `puzzle`, `attempts`, `stars` FROM `puzzle_results` WHERE `user` = ? AND `puzzle` LIKE 'mined:%'",
        )
        .bind(&key)
        .fetch_all(&self.pool)
        .await
        .unwrap_or_default();
        let mut results: HashMap<String, (i64, i64)> = HashMap::new();
        for r in res_rows {
            let pid = r.try_get::<String, _>(0).unwrap_or_default();
            let short = pid.strip_prefix("mined:").unwrap_or(&pid).to_string();
            results.insert(short, (r.try_get::<i64, _>(1).unwrap_or(0), r.try_get::<i64, _>(2).unwrap_or(0)));
        }
        let out: Vec<Value> = rows
            .iter()
            .map(|r| {
                let id = r.try_get::<String, _>(0).unwrap_or_default();
                let raw = r.try_get::<String, _>(4).unwrap_or_else(|_| "{}".into());
                let pz: Value = serde_json::from_str(&raw).unwrap_or_else(|_| json!({}));
                let (attempts, stars) = results.get(&id).copied().unwrap_or((0, 0));
                json!({
                    "id": id,
                    "created": r.try_get::<i64, _>(1).unwrap_or(0),
                    "depth": r.try_get::<i64, _>(2).unwrap_or(0),
                    "source": r.try_get::<Option<String>, _>(3).ok().flatten().unwrap_or_default(),
                    "name": pz.get("name").and_then(Value::as_str).unwrap_or(&id),
                    "text": pz.get("text").and_then(Value::as_str).unwrap_or("Win from this mined position."),
                    "attempts": attempts,
                    "stars": stars,
                })
            })
            .collect();
        Outcome::Result(Value::Array(out))
    }

    async fn rpc_career_hordes(&self, user: &str) -> Outcome {
        let key = user_key(user);
        let data = self.content();
        let mut scores: HashMap<String, (i64, Option<i64>, Option<i64>)> = HashMap::new();
        if let Some(solo) = self.solo_pool() {
            let rows = sqlx::query(
                "SELECT `board`, `attempts`, `v1`, `v2` FROM `scores` WHERE `mode` = 'horde' AND `user` = ?",
            )
            .bind(&key)
            .fetch_all(&solo)
            .await
            .unwrap_or_default();
            for r in rows {
                scores.insert(
                    r.try_get::<String, _>(0).unwrap_or_default(),
                    (
                        r.try_get::<i64, _>(1).unwrap_or(0),
                        r.try_get::<Option<i64>, _>(2).ok().flatten(),
                        r.try_get::<Option<i64>, _>(3).ok().flatten(),
                    ),
                );
            }
        }
        let stat_rows =
            sqlx::query("SELECT `counter`, `value` FROM `stats` WHERE `user` = ? AND `counter` LIKE 'horde_%'")
                .bind(&key)
                .fetch_all(&self.pool)
                .await
                .unwrap_or_default();
        let beaten_stats: HashSet<String> = stat_rows
            .iter()
            .filter(|r| r.try_get::<i64, _>(1).unwrap_or(0) > 0)
            .map(|r| r.try_get::<String, _>(0).unwrap_or_default())
            .collect();
        let out: Vec<Value> = data
            .hordes
            .iter()
            .map(|h| {
                let mut v = h.clone();
                let id = h.get("id").and_then(Value::as_str).unwrap_or("");
                let survive = h.get("survive").and_then(Value::as_i64).unwrap_or(8);
                let (attempts, best_turns, best_life) = scores.get(id).copied().unwrap_or((0, None, None));
                let beaten = beaten_stats.contains(&format!("horde_{id}")) || best_turns.is_some_and(|t| t >= survive);
                if let Some(obj) = v.as_object_mut() {
                    obj.insert("attempts".into(), json!(attempts));
                    obj.insert("beaten".into(), json!(beaten));
                    if let Some(bt) = best_turns {
                        obj.insert("bestTurns".into(), json!(bt));
                    }
                    if let Some(bl) = best_life {
                        obj.insert("bestLife".into(), json!(bl));
                    }
                }
                v
            })
            .collect();
        Outcome::Result(Value::Array(out))
    }

    async fn rpc_career_archenemy(&self, user: &str) -> Outcome {
        let key = user_key(user);
        let data = self.content();
        let stat_rows =
            sqlx::query("SELECT `counter`, `value` FROM `stats` WHERE `user` = ? AND `counter` LIKE 'archenemy_%'")
                .bind(&key)
                .fetch_all(&self.pool)
                .await
                .unwrap_or_default();
        let beaten_set: HashSet<String> = stat_rows
            .iter()
            .filter(|r| r.try_get::<i64, _>(1).unwrap_or(0) > 0)
            .map(|r| r.try_get::<String, _>(0).unwrap_or_default())
            .collect();
        let encounters: Vec<Value> = data
            .archenemy_encounters
            .iter()
            .map(|e| {
                let mut v = e.clone();
                let id = e.get("id").and_then(Value::as_str).unwrap_or("");
                if let Some(obj) = v.as_object_mut() {
                    obj.insert("beaten".into(), json!(beaten_set.contains(&format!("archenemy_{id}"))));
                }
                v
            })
            .collect();
        Outcome::Result(json!({
            "schemes": data.schemes,
            "encounters": encounters,
        }))
    }

    async fn rpc_career_thg(&self, user: &str) -> Outcome {
        let key = user_key(user);
        let data = self.content();
        let stat_rows =
            sqlx::query("SELECT `counter`, `value` FROM `stats` WHERE `user` = ? AND `counter` LIKE 'thg_%'")
                .bind(&key)
                .fetch_all(&self.pool)
                .await
                .unwrap_or_default();
        let beaten_set: HashSet<String> = stat_rows
            .iter()
            .filter(|r| r.try_get::<i64, _>(1).unwrap_or(0) > 0)
            .map(|r| r.try_get::<String, _>(0).unwrap_or_default())
            .collect();
        let pairs: Vec<Value> = data
            .thg_pairs
            .iter()
            .map(|p| {
                let mut v = p.clone();
                let id = p.get("id").and_then(Value::as_str).unwrap_or("");
                if let Some(obj) = v.as_object_mut() {
                    obj.insert("beaten".into(), json!(beaten_set.contains(&format!("thg_{id}"))));
                    if let Some(enemies) = p.get("enemies").and_then(Value::as_array) {
                        let names: Vec<Value> = enemies
                            .iter()
                            .filter_map(|e| {
                                e.as_str().or_else(|| e.get("name").and_then(Value::as_str)).map(|s| json!(s))
                            })
                            .collect();
                        obj.insert("enemies".into(), Value::Array(names));
                    }
                }
                v
            })
            .collect();
        Outcome::Result(json!({
            "pairs": pairs,
            "partners": data.thg_partners,
        }))
    }

    async fn rpc_career_challenge(&self, user: &str) -> Outcome {
        let key = user_key(user);
        let data = self.content();
        let (_, week) = crate::career::utc_day_and_week(now_ms());
        let mut ch = data
            .weekly_challenge(&week)
            .cloned()
            .unwrap_or_else(|| json!({"id": "weekly", "name": "Weekly Trial", "text": "Win the weekly trial."}));
        let row = sqlx::query("SELECT `attempts`, `won`, `best_turns`, `best_life` FROM `challenge_results` WHERE `user` = ? AND `week` = ?")
            .bind(&key)
            .bind(&week)
            .fetch_optional(&self.pool)
            .await
            .ok()
            .flatten();
        let (attempts, won, best_turns, best_life) = match row {
            Some(r) => (
                r.try_get::<i64, _>(0).unwrap_or(0),
                r.try_get::<i64, _>(1).unwrap_or(0) != 0,
                r.try_get::<Option<i64>, _>(2).ok().flatten(),
                r.try_get::<Option<i64>, _>(3).ok().flatten(),
            ),
            None => (0, false, None, None),
        };
        let mut board = Vec::new();
        if let Some(solo) = self.solo_pool() {
            let rows = sqlx::query(
                "SELECT `user`, `v1`, `v2`, `attempts` FROM `scores` WHERE `mode` = 'weekly-challenge' AND `board` = ? \
                 ORDER BY `v1` IS NULL, `v1` ASC, `v2` DESC LIMIT 20",
            )
            .bind(&week)
            .fetch_all(&solo)
            .await
            .unwrap_or_default();
            for (idx, r) in rows.iter().enumerate() {
                let u = r.try_get::<String, _>(0).unwrap_or_default();
                let turns = r.try_get::<Option<i64>, _>(1).ok().flatten();
                let life = r.try_get::<Option<i64>, _>(2).ok().flatten();
                board.push(json!({
                    "rank": idx + 1,
                    "user": u,
                    "attempts": r.try_get::<i64, _>(3).unwrap_or(0),
                    "won": turns.is_some(),
                    "turns": turns,
                    "life": life,
                    "you": u.eq_ignore_ascii_case(&key),
                }));
            }
        }
        if let Some(obj) = ch.as_object_mut() {
            obj.insert("week".into(), json!(week));
            obj.entry("rule".to_string()).or_insert_with(|| json!("turns"));
            obj.insert("boardMode".into(), json!("weekly-challenge"));
            obj.insert("attempts".into(), json!(attempts));
            obj.insert("won".into(), json!(won));
            obj.insert("completed".into(), json!(won));
            if let Some(bt) = best_turns {
                obj.insert("bestTurns".into(), json!(bt));
            }
            if let Some(bl) = best_life {
                obj.insert("bestLife".into(), json!(bl));
            }
            obj.insert("board".into(), Value::Array(board));
        }
        Outcome::Result(ch)
    }

    async fn rpc_career_pets(&self, user: &str) -> Outcome {
        let rows = sqlx::query("SELECT `petId`, `bond`, `style` FROM `career_pets` WHERE `player` = ?")
            .bind(user)
            .fetch_all(&self.pool)
            .await
            .unwrap_or_default();
        let out: Vec<Value> = rows
            .iter()
            .map(|r| {
                json!({
                    "petId": r.try_get::<String, _>(0).unwrap_or_default(),
                    "bond": r.try_get::<i64, _>(1).unwrap_or(0),
                    "style": r.try_get::<String, _>(2).unwrap_or_else(|_| "default".into()),
                })
            })
            .collect();
        Outcome::Result(Value::Array(out))
    }

    async fn rpc_career_set_pet_style(&self, user: &str, params: &[Value]) -> Outcome {
        let pet_id = params.first().and_then(Value::as_str).unwrap_or("").trim().to_ascii_lowercase();
        if pet_id.is_empty() {
            return Outcome::error(INVALID_PARAMS, "petId is required");
        }
        let raw_style = params.get(1).and_then(Value::as_str).map(|s| s.trim().to_ascii_lowercase());
        let chosen_style = match raw_style.as_deref() {
            None | Some("") | Some("none") | Some("default") => None,
            Some(s) => Some(s),
        };
        if let Some(style) = chosen_style {
            if pet_style_required_tier(style).is_none() {
                return Outcome::error(INVALID_PARAMS, "Unknown companion style.");
            }
        }
        if !self.user_owns_pet(user, &pet_id).await {
            return Outcome::error(NOT_AUTHORIZED, "You have not unlocked this companion.");
        }
        let bond: i64 =
            sqlx::query_scalar("SELECT `bond` FROM `career_pets` WHERE `player` = ? AND LOWER(`petId`) = ? LIMIT 1")
                .bind(user)
                .bind(&pet_id)
                .fetch_optional(&self.pool)
                .await
                .ok()
                .flatten()
                .unwrap_or(0);
        let tier = pet_tier_for_bond(bond);
        if let Some(style) = chosen_style {
            let needed = pet_style_required_tier(style).unwrap_or(i64::MAX);
            if tier < needed {
                return Outcome::error(
                    INVALID_PARAMS,
                    format!("Reach Bond Tier {needed} with this companion to equip that style."),
                );
            }
        }
        let stored_style = chosen_style.unwrap_or("default");
        let _ = sqlx::query(
            "INSERT INTO `career_pets` (`player`, `petId`, `bond`, `style`) VALUES (?, ?, ?, ?) \
             ON CONFLICT(`player`, `petId`) DO UPDATE SET `style` = excluded.`style`",
        )
        .bind(user)
        .bind(&pet_id)
        .bind(bond)
        .bind(stored_style)
        .execute(&self.pool)
        .await;
        Outcome::Result(json!({
            "petId": pet_id,
            "bond": bond,
            "style": stored_style,
        }))
    }

    async fn user_owns_pet(&self, user: &str, pet_id: &str) -> bool {
        let key = user_key(user);
        let unlocked = sqlx::query_scalar::<_, i64>(
            "SELECT 1 FROM `unlocks` WHERE `user` = ? AND `kind` = 'pet' AND LOWER(`item`) = ? LIMIT 1",
        )
        .bind(&key)
        .bind(pet_id)
        .fetch_optional(&self.pool)
        .await
        .ok()
        .flatten()
        .is_some();
        if unlocked {
            return true;
        }
        let is_free = self.content().build_cosmetics_catalog().iter().any(|item| {
            item.get("kind").and_then(Value::as_str) == Some("pet")
                && item.get("free").and_then(Value::as_bool) == Some(true)
                && item.get("id").and_then(Value::as_str).is_some_and(|id| id.eq_ignore_ascii_case(pet_id))
        });
        if is_free {
            return true;
        }
        if let Some(db_dir) = self.sessions.db_dir() {
            if let Some(mut conn) = crate::support::open_read_only(&db_dir.join("support.db")).await {
                let has_perk = sqlx::query_scalar::<_, i64>(
                    "SELECT 1 FROM perks WHERE account = ? AND kind = 'pet' AND LOWER(item) = ? LIMIT 1",
                )
                .bind(user)
                .bind(pet_id)
                .fetch_optional(&mut conn)
                .await
                .ok()
                .flatten()
                .is_some();
                if has_perk {
                    return true;
                }
            }
        }
        false
    }

    async fn rpc_game_emote(&self, user: &str, params: &[Value]) -> Outcome {
        let game_id = params.first().and_then(Value::as_str).unwrap_or("").trim();
        let emote = params.get(1).and_then(Value::as_str).unwrap_or("").trim();
        if game_id.is_empty() || emote.is_empty() {
            return Outcome::Result(Value::Bool(false));
        }
        let lobby = self.lobby.read().unwrap().clone();
        let Some(lobby) = lobby else {
            return Outcome::Result(Value::Bool(false));
        };
        let Some(table) = lobby.table_for_game(game_id) else {
            return Outcome::Result(Value::Bool(false));
        };
        let is_seated = table.seats.iter().any(|s| {
            !s.player_type.to_ascii_lowercase().contains("computer")
                && s.player_name.as_deref().is_some_and(|n| n.eq_ignore_ascii_case(user))
        });
        if !is_seated {
            return Outcome::Result(Value::Bool(false));
        }
        if !self.user_can_use_emote(user, emote).await {
            return Outcome::Result(Value::Bool(false));
        }
        let event = json!({
            "method": "GAME_EMOTE",
            "objectId": game_id,
            "data": {"player": user, "emote": emote, "at": now_ms()},
        });
        let mut recipients: HashSet<String> = HashSet::new();
        for seat in &table.seats {
            if !seat.player_type.to_ascii_lowercase().contains("computer") {
                if let Some(name) = seat.player_name.as_deref().filter(|n| !n.trim().is_empty()) {
                    recipients.insert(name.to_lowercase());
                }
            }
        }
        for watcher in table.watchers.iter().chain(lobby.watchers_for_game(game_id).iter()) {
            if !watcher.trim().is_empty() {
                recipients.insert(watcher.to_lowercase());
            }
        }
        for recipient in recipients {
            self.sessions.push_to_user(&recipient, event.clone());
        }
        Outcome::Result(Value::Bool(true))
    }

    async fn user_can_use_emote(&self, user: &str, emote: &str) -> bool {
        if FREE_EMOTE_PHRASES.contains(&emote) {
            return true;
        }
        let catalog = self.content().build_cosmetics_catalog();
        let mut found_set: Option<(String, bool)> = None;
        for item in &catalog {
            if item.get("kind").and_then(Value::as_str) != Some("emote") {
                continue;
            }
            let Some(set_id) = item.get("id").and_then(Value::as_str).filter(|s| !s.is_empty()) else {
                continue;
            };
            let has_sticker = item
                .get("stickers")
                .and_then(Value::as_array)
                .is_some_and(|arr| arr.iter().any(|s| s.get("id").and_then(Value::as_str) == Some(emote)));
            if has_sticker {
                let is_free = item.get("free").and_then(Value::as_bool) == Some(true);
                found_set = Some((set_id.to_string(), is_free));
                break;
            }
        }
        let Some((set_id, is_free)) = found_set else {
            return false;
        };
        if is_free {
            return true;
        }
        let key = user_key(user);
        sqlx::query_scalar::<_, i64>(
            "SELECT 1 FROM `unlocks` WHERE `user` = ? AND `kind` = 'emote' AND `item` = ? LIMIT 1",
        )
        .bind(&key)
        .bind(&set_id)
        .fetch_optional(&self.pool)
        .await
        .ok()
        .flatten()
        .is_some()
    }

    async fn rpc_career_profile_of(&self, params: &[Value]) -> Outcome {
        let target = params.first().and_then(Value::as_str).unwrap_or("").trim();
        let row = sqlx::query("SELECT `user`, `xp`, `show_progress` FROM `profile` WHERE `user` = ?")
            .bind(user_key(target))
            .fetch_optional(&self.pool)
            .await
            .ok()
            .flatten();
        let Some(r) = row else {
            return Outcome::Result(Value::Null);
        };
        if r.try_get::<i64, _>(2).unwrap_or(1) == 0 {
            return Outcome::Result(Value::Null);
        }
        let xp = r.try_get::<i64, _>(1).unwrap_or(0);
        Outcome::Result(json!({
            "player": r.try_get::<String, _>(0).unwrap_or_default(),
            "level": crate::career::xp_into_level(xp).0,
            "xp": xp,
            "renown": crate::career::renown_for(xp, DEFAULT_RENOWN_XP),
        }))
    }

    async fn active_limited_run(&self, key: &str) -> Option<(String, u32, u32, LimitedRunData)> {
        let row = sqlx::query(
            "SELECT `id`, `wins`, `losses`, `data` FROM `runs` \
             WHERE `user` = ? AND `kind` IN ('sealed', 'draft') AND `state` = 'active' \
             ORDER BY `started` DESC LIMIT 1",
        )
        .bind(key)
        .fetch_optional(&self.pool)
        .await
        .ok()
        .flatten()?;
        let id = row.try_get::<String, _>(0).unwrap_or_default();
        let wins = row.try_get::<i64, _>(1).unwrap_or(0).max(0) as u32;
        let losses = row.try_get::<i64, _>(2).unwrap_or(0).max(0) as u32;
        let raw = row.try_get::<String, _>(3).unwrap_or_default();
        let data: LimitedRunData = serde_json::from_str(&raw).ok()?;
        Some((id, wins, losses, data))
    }

    async fn rpc_limited_state(&self, user: &str) -> Outcome {
        let key = user_key(user);
        let rows = sqlx::query(
            "SELECT `id`, `state`, `wins`, `losses`, `data` FROM `runs` \
             WHERE `user` = ? AND `kind` IN ('sealed', 'draft') \
             ORDER BY `started` DESC LIMIT 12",
        )
        .bind(&key)
        .fetch_all(&self.pool)
        .await
        .unwrap_or_default();
        let mut active: Option<Value> = None;
        let mut recent: Vec<Value> = Vec::new();
        for r in rows {
            let id = r.try_get::<String, _>(0).unwrap_or_default();
            let state = r.try_get::<String, _>(1).unwrap_or_default();
            let wins = r.try_get::<i64, _>(2).unwrap_or(0).max(0) as u32;
            let losses = r.try_get::<i64, _>(3).unwrap_or(0).max(0) as u32;
            let raw = r.try_get::<String, _>(4).unwrap_or_default();
            let Ok(data) = serde_json::from_str::<LimitedRunData>(&raw) else { continue };
            if state == "active" && active.is_none() {
                active = Some(data.to_json(&id, &state, wins, losses, true));
            } else if state != "active" && recent.len() < 10 {
                recent.push(data.to_json(&id, &state, wins, losses, false));
            }
        }
        Outcome::Result(json!({
            "sealedEntry": LIMITED_SEALED_ENTRY,
            "draftEntry": LIMITED_DRAFT_ENTRY,
            "sealedRewards": limited_rewards_table("sealed", "classic"),
            "draftRewards": limited_rewards_table("draft", "classic"),
            "shapes": limited_shapes_json(),
            "run": active,
            "active": active,
            "recent": recent,
            "history": recent,
        }))
    }

    async fn rpc_limited_start(&self, user: &str, params: &[Value], catalog: Option<&Catalog>) -> Outcome {
        let key = user_key(user);
        self.ensure_profile(user).await;
        if self.active_limited_run(&key).await.is_some() {
            return Outcome::error(INVALID_PARAMS, "Finish or abandon your current Limited run first.");
        }
        let kind_raw = params.first().and_then(Value::as_str).unwrap_or("draft").trim().to_ascii_lowercase();
        let kind = match kind_raw.as_str() {
            "sealed" => "sealed",
            "draft" | "cube" => "draft",
            _ => return Outcome::error(INVALID_PARAMS, "Choose sealed, draft or cube."),
        };
        let is_cube = kind_raw == "cube";
        let set_code = params.get(1).and_then(Value::as_str).unwrap_or("FDN").trim().to_string();
        let shape =
            match params.get(2).and_then(Value::as_str).unwrap_or("classic").trim().to_ascii_lowercase().as_str() {
                "arena" => "arena",
                "league" => "league",
                "classic" | "" => "classic",
                _ => return Outcome::error(INVALID_PARAMS, "A run is classic, arena or league."),
            };
        let entry_fee = limited_entry(kind);
        let coins: i64 = sqlx::query_scalar("SELECT `coins` FROM `profile` WHERE `user` = ?")
            .bind(&key)
            .fetch_optional(&self.pool)
            .await
            .ok()
            .flatten()
            .unwrap_or(0);
        if coins < entry_fee {
            return Outcome::error(INVALID_PARAMS, format!("A {kind} run costs {entry_fee} coins (you have {coins})."));
        }
        let Some(cat) = catalog else {
            return Outcome::error(INTERNAL_ERROR, "Catalog is not available for Limited packs.");
        };
        let Ok((info, pool_cards)) = cat.booster_pool(&set_code).await else {
            return Outcome::error(INVALID_PARAMS, format!("Set {set_code} does not have a booster pool."));
        };
        let set_name = info.code.clone();
        let pack_count = if kind == "sealed" { 6 } else { 3 };
        let mut rng = SeededRng::new(now_ms() as u64);
        let mut packs: Vec<Vec<LimitedCard>> = Vec::new();
        for _ in 0..pack_count {
            let p = generate_booster(&info, &pool_cards, &mut rng);
            if p.is_empty() {
                return Outcome::error(INVALID_PARAMS, format!("Set {set_code} cannot generate booster packs."));
            }
            packs.push(p);
        }
        // Charge entry fee atomically
        let charged = sqlx::query("UPDATE `profile` SET `coins` = `coins` - ? WHERE `user` = ? AND `coins` >= ?")
            .bind(entry_fee)
            .bind(&key)
            .bind(entry_fee)
            .execute(&self.pool)
            .await
            .map(|r| r.rows_affected() == 1)
            .unwrap_or(false);
        if !charged {
            return Outcome::error(INVALID_PARAMS, format!("A {kind} run costs {entry_fee} coins."));
        }
        let id = uuid::Uuid::new_v4().to_string();
        let now = now_ms();
        let data = if kind == "sealed" {
            let pool: Vec<LimitedCard> = packs.into_iter().flatten().collect();
            let built = auto_build_limited_deck(&pool, &set_code, &mut rng);
            let added = if is_cube { Vec::new() } else { self.grant_limited_cards_to_collection(&key, &pool).await };
            LimitedRunData {
                kind: kind.into(),
                shape: shape.into(),
                set_code,
                set_name,
                phase: "build".into(),
                round: pack_count,
                pick: 0,
                current_pack: Vec::new(),
                unopened: Vec::new(),
                pool,
                added,
                deck: limited_deck_info_list(&built.main),
                cards_kept: true,
                cube: is_cube,
            }
        } else {
            let first = packs.remove(0);
            LimitedRunData {
                kind: kind.into(),
                shape: shape.into(),
                set_code,
                set_name,
                phase: "draft".into(),
                round: 1,
                pick: 1,
                current_pack: first,
                unopened: packs,
                pool: Vec::new(),
                added: Vec::new(),
                deck: json!([]),
                cards_kept: false,
                cube: is_cube,
            }
        };
        let raw = serde_json::to_string(&data).unwrap_or_else(|_| "{}".into());
        let _ = sqlx::query(
            "INSERT INTO `runs` (`id`, `user`, `kind`, `started`, `ended`, `state`, `wins`, `losses`, `data`) \
             VALUES (?, ?, ?, ?, NULL, 'active', 0, 0, ?)",
        )
        .bind(&id)
        .bind(&key)
        .bind(kind)
        .bind(now)
        .bind(&raw)
        .execute(&self.pool)
        .await;
        Outcome::Result(data.to_json(&id, "active", 0, 0, true))
    }

    async fn rpc_limited_pick(&self, user: &str, params: &[Value]) -> Outcome {
        let key = user_key(user);
        let idx = params.first().and_then(Value::as_u64).unwrap_or(0) as usize;
        let Some((id, wins, losses, mut run)) = self.active_limited_run(&key).await else {
            return Outcome::error(INVALID_PARAMS, "No active Career Limited run");
        };
        if run.phase != "draft" {
            return Outcome::error(INVALID_PARAMS, "The draft is over.");
        }
        if idx >= run.current_pack.len() {
            return Outcome::error(INVALID_PARAMS, "Pick index out of range");
        }
        let picked = run.current_pack.remove(idx);
        run.pool.push(picked);
        if !run.current_pack.is_empty() {
            let bot_i = bot_pick_index(&run.current_pack, &[]);
            run.current_pack.remove(bot_i);
        }
        if run.current_pack.is_empty() {
            if !run.unopened.is_empty() {
                run.current_pack = run.unopened.remove(0);
                run.round += 1;
                run.pick = 1;
            } else {
                run.phase = "build".into();
                let mut rng = SeededRng::new(now_ms() as u64);
                let built = auto_build_limited_deck(&run.pool, &run.set_code, &mut rng);
                run.deck = limited_deck_info_list(&built.main);
                if !run.cards_kept && !run.cube {
                    run.added = self.grant_limited_cards_to_collection(&key, &run.pool).await;
                    run.cards_kept = true;
                }
            }
        } else {
            run.pick += 1;
        }
        let raw = serde_json::to_string(&run).unwrap_or_else(|_| "{}".into());
        let _ =
            sqlx::query("UPDATE `runs` SET `data` = ? WHERE `id` = ?").bind(&raw).bind(&id).execute(&self.pool).await;
        Outcome::Result(run.to_json(&id, "active", wins, losses, true))
    }

    async fn rpc_limited_coach(&self, user: &str) -> Outcome {
        let key = user_key(user);
        let Some((_id, _wins, _losses, run)) = self.active_limited_run(&key).await else {
            return Outcome::error(INVALID_PARAMS, "No active Career Limited run");
        };
        let best_idx = bot_pick_index(&run.current_pack, &run.pool);
        let scored: Vec<Value> = run
            .current_pack
            .iter()
            .enumerate()
            .map(|(i, c)| {
                json!({
                    "index": i,
                    "name": c.name,
                    "score": score_draft_pick(c, &run.pool),
                })
            })
            .collect();
        Outcome::Result(json!({
            "recommendedIndex": best_idx,
            "recommendedCard": run.current_pack.get(best_idx).map(|c| c.name.as_str()),
            "scores": scored,
        }))
    }

    async fn rpc_limited_deck(&self, user: &str, params: &[Value]) -> Outcome {
        let key = user_key(user);
        let Some((id, wins, losses, mut run)) = self.active_limited_run(&key).await else {
            return Outcome::error(INVALID_PARAMS, "No active Career Limited run");
        };
        let deck = params.first().cloned().unwrap_or_else(|| json!([]));
        if let Err(err) = validate_limited_deck(&run, &deck) {
            return err;
        }
        run.deck = deck;
        run.phase = "play".into();
        let raw = serde_json::to_string(&run).unwrap_or_else(|_| "{}".into());
        let _ =
            sqlx::query("UPDATE `runs` SET `data` = ? WHERE `id` = ?").bind(&raw).bind(&id).execute(&self.pool).await;
        Outcome::Result(run.to_json(&id, "active", wins, losses, true))
    }

    async fn rpc_limited_abandon(&self, user: &str) -> Outcome {
        let key = user_key(user);
        let Some((id, wins, losses, mut run)) = self.active_limited_run(&key).await else {
            return Outcome::error(INVALID_PARAMS, "You have no limited run going.");
        };
        if !run.cards_kept && !run.cube && !run.pool.is_empty() {
            run.added = self.grant_limited_cards_to_collection(&key, &run.pool).await;
            run.cards_kept = true;
        }
        run.phase = "abandoned".into();
        let raw = serde_json::to_string(&run).unwrap_or_else(|_| "{}".into());
        let _ = sqlx::query("UPDATE `runs` SET `state` = 'abandoned', `ended` = ?, `data` = ? WHERE `id` = ?")
            .bind(now_ms())
            .bind(&raw)
            .bind(&id)
            .execute(&self.pool)
            .await;
        Outcome::Result(run.to_json(&id, "abandoned", wins, losses, true))
    }

    fn require_lobby(&self) -> Result<Arc<LobbyManager>, Outcome> {
        self.lobby
            .read()
            .unwrap()
            .clone()
            .ok_or_else(|| Outcome::error(INTERNAL_ERROR, "Lobby manager is not configured"))
    }

    fn has_active_run_table(&self, user: &str, opp_prefix: &str) -> bool {
        let Some(lobby) = self.lobby.read().unwrap().clone() else {
            return false;
        };
        lobby.active_games_for_user(user).into_iter().any(|(_, game_id, _, _)| {
            lobby.table_for_game(&game_id).is_some_and(|t| {
                t.options
                    .get("career")
                    .and_then(|c| c.get("opponent"))
                    .and_then(Value::as_str)
                    .is_some_and(|opp| opp == opp_prefix || opp.starts_with(&format!("{opp_prefix}:")))
            })
        })
    }

    async fn validate_career_deck_ownership(&self, user: &str, deck: &Value) -> Result<(), Outcome> {
        let key = user_key(user);
        let starter: String = sqlx::query_scalar("SELECT `starter` FROM `profile` WHERE `user` = ?")
            .bind(&key)
            .fetch_optional(&self.pool)
            .await
            .ok()
            .flatten()
            .unwrap_or_default();
        if starter.trim().is_empty() {
            return Ok(());
        }
        let mut needed: HashMap<String, (String, i64)> = HashMap::new();
        for section in ["cards", "sideboard", "commanders"] {
            let Some(arr) = deck.get(section).and_then(Value::as_array) else { continue };
            for item in arr {
                let (name, amount) = if let Some(s) = item.as_str() {
                    (s.trim(), 1i64)
                } else if let Some(obj) = item.as_object() {
                    let Some(n) = obj
                        .get("cardName")
                        .or_else(|| obj.get("name"))
                        .and_then(Value::as_str)
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                    else {
                        continue;
                    };
                    let amt = obj.get("amount").or_else(|| obj.get("count")).and_then(Value::as_i64).unwrap_or(1);
                    (n, amt)
                } else {
                    continue;
                };
                if name.is_empty() {
                    continue;
                }
                if amount <= 0 {
                    return Err(Outcome::error(INVALID_PARAMS, "Card amount must be positive."));
                }
                if crate::career::BASIC_NAMES.iter().any(|b| b.eq_ignore_ascii_case(name)) {
                    continue;
                }
                let entry = needed.entry(name.to_lowercase()).or_insert_with(|| (name.to_string(), 0));
                entry.1 = entry.1.saturating_add(amount);
            }
        }
        if needed.is_empty() {
            return Ok(());
        }
        let rows =
            sqlx::query("SELECT LOWER(`name`), SUM(`count`) FROM `cards` WHERE `user` = ? GROUP BY LOWER(`name`)")
                .bind(&key)
                .fetch_all(&self.pool)
                .await
                .unwrap_or_default();
        let mut owned: HashMap<String, i64> = HashMap::new();
        for r in rows {
            let name_lc: String = r.try_get(0).unwrap_or_default();
            let count: i64 = r.try_get(1).unwrap_or(0);
            owned.insert(name_lc, count);
        }
        for (name_lc, (display_name, want)) in needed {
            let have = owned.get(&name_lc).copied().unwrap_or(0);
            if want > have {
                return Err(Outcome::error(
                    INVALID_PARAMS,
                    format!("You do not own enough copies of {display_name} ({have}/{want})."),
                ));
            }
        }
        Ok(())
    }

    async fn opponent_tier_open(&self, key: &str, opponents: &[Value], tier: i64) -> bool {
        if tier <= 1 {
            return true;
        }
        let rows = sqlx::query("SELECT opponent, COUNT(*) FROM payouts WHERE user = ? AND won = 1 GROUP BY opponent")
            .bind(key)
            .fetch_all(&self.pool)
            .await
            .unwrap_or_default();
        let mut wins_map: HashMap<String, i64> = HashMap::new();
        for r in rows {
            wins_map.insert(r.try_get::<String, _>(0).unwrap_or_default(), r.try_get::<i64, _>(1).unwrap_or(0));
        }
        let prev_wins: i64 = opponents
            .iter()
            .filter(|o| o.get("tier").and_then(Value::as_i64).unwrap_or(1) == tier - 1)
            .map(|o| {
                let oid = o.get("id").and_then(Value::as_str).unwrap_or("");
                wins_map.get(oid).copied().unwrap_or(0)
            })
            .sum();
        prev_wins >= crate::career::WINS_TO_UNLOCK_NEXT_TIER
    }

    async fn puzzle_is_open(&self, key: &str, data: &CareerData, puzzle_id: &str) -> bool {
        let rows = sqlx::query("SELECT `puzzle`, `solved_at` FROM `puzzle_results` WHERE `user` = ?")
            .bind(key)
            .fetch_all(&self.pool)
            .await
            .unwrap_or_default();
        let solved_map: HashMap<String, bool> = rows
            .iter()
            .map(|r| {
                (r.try_get::<String, _>(0).unwrap_or_default(), r.try_get::<Option<i64>, _>(1).ok().flatten().is_some())
            })
            .collect();
        let mut prev_solved: HashMap<String, bool> = HashMap::new();
        let mut in_series: HashMap<String, usize> = HashMap::new();
        for pz in &data.puzzles {
            let id = pz.get("id").and_then(Value::as_str).unwrap_or("");
            let series = pz.get("series").and_then(Value::as_str).unwrap_or("").to_string();
            let place = {
                let e = in_series.entry(series.clone()).or_insert(0);
                *e += 1;
                *e
            };
            let solved = solved_map.get(id).copied().unwrap_or(false);
            let open = place <= if series.is_empty() { 3 } else { 1 }
                || prev_solved.get(&series).copied().unwrap_or(true)
                || solved;
            if id == puzzle_id {
                return open;
            }
            prev_solved.insert(series, solved);
        }
        false
    }

    async fn resolve_free_or_player_deck(
        &self,
        user: &str,
        custom_deck: Option<&Value>,
        deck_file: Option<&str>,
    ) -> Result<Value, Outcome> {
        if let Some(deck) = custom_deck.filter(|v| deck_has_cards(v)) {
            return Ok(deck.clone());
        }
        if let Some(f) = deck_file {
            if let Some(d) = self.content().resolve_deck(f) {
                return Ok(d);
            }
        }
        self.resolve_player_deck(user, None, false).await
    }

    async fn resolve_player_deck(
        &self,
        user: &str,
        provided: Option<&Value>,
        commander: bool,
    ) -> Result<Value, Outcome> {
        if let Some(deck) = provided.filter(|v| deck_has_cards(v)) {
            self.validate_career_deck_ownership(user, deck).await?;
            return Ok(deck.clone());
        }
        self.ensure_starter_deck_row(user).await;
        let key = user_key(user);
        // Prefer an active deck matching the requested format so a Commander precon never loads into a 60-card duel.
        let fmt_sql = if commander {
            "SELECT `deck` FROM `career_decks` WHERE `user` = ? AND LOWER(`format`) LIKE '%commander%' \
             ORDER BY `active` DESC, `updated` DESC LIMIT 1"
        } else {
            "SELECT `deck` FROM `career_decks` WHERE `user` = ? AND LOWER(`format`) NOT LIKE '%commander%' \
             ORDER BY `active` DESC, `updated` DESC LIMIT 1"
        };
        let row: Option<String> =
            sqlx::query_scalar(fmt_sql).bind(&key).fetch_optional(&self.pool).await.ok().flatten();
        if let Some(raw) = row {
            if let Ok(parsed) = serde_json::from_str::<Value>(&raw) {
                if deck_has_cards(&parsed) {
                    return Ok(parsed);
                }
            }
        }
        if commander {
            Ok(self.data_fallback_deck(true))
        } else {
            Ok(self.data_fallback_deck(false))
        }
    }

    fn data_fallback_deck(&self, commander: bool) -> Value {
        let data = self.content();
        if let Some(d) = data.starters.iter().find_map(|s| {
            let is_cmdr = is_commander_starter(s);
            if is_cmdr == commander {
                s.get("deck")
                    .or_else(|| s.get("file"))
                    .and_then(Value::as_str)
                    .and_then(|f| data.resolve_deck(f).or_else(|| data.resolve_deck(&format!("starters/{f}"))))
            } else {
                None
            }
        }) {
            return d;
        }
        if let Some(d) = data.meta_library.iter().find_map(|m| {
            let dt = m.get("deckType").and_then(Value::as_str).unwrap_or("").to_ascii_lowercase();
            let is_cmdr = dt.contains("commander");
            if is_cmdr == commander {
                m.get("file").and_then(Value::as_str).and_then(|f| data.resolve_deck(f))
            } else {
                None
            }
        }) {
            return d;
        }
        if commander {
            default_commander_deck("Ghalta, Primal Hunger", "G")
        } else {
            default_constructed_deck("R")
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn launch_mode_match(
        &self,
        user: &str,
        table_name: &str,
        game_type: &str,
        deck_type: &str,
        options: Value,
        player_deck: Value,
        ai_seats: Vec<(String, i64, Value)>,
    ) -> Result<(String, String), Outcome> {
        let lobby = self.require_lobby()?;
        let mut seats = Vec::with_capacity(1 + ai_seats.len());
        seats.push(SeatLaunch { name: user.to_string(), player_type: "HUMAN".into(), skill: 6, deck: player_deck });
        let mut used_names = std::collections::HashSet::new();
        used_names.insert(user.to_lowercase());
        for (raw_name, skill, deck) in ai_seats {
            let mut seat_name = if raw_name.trim().is_empty() { "AI Opponent".into() } else { raw_name };
            let base = seat_name.clone();
            let mut suffix = 2usize;
            while !used_names.insert(seat_name.to_lowercase()) {
                seat_name = format!("{base} {suffix}");
                suffix += 1;
            }
            seats.push(SeatLaunch {
                name: seat_name,
                player_type: "COMPUTER_MAD".into(),
                skill: skill.clamp(1, 10),
                deck,
            });
        }
        let mut options = options;
        if let Some(obj) = options.as_object_mut() {
            obj.entry("noPractice".to_string()).or_insert_with(|| json!(true));
        }
        lobby
            .create_and_start_match(user, table_name, game_type, deck_type, options, seats)
            .map_err(|e| Outcome::error(INVALID_PARAMS, e))
    }

    async fn rpc_career_play(&self, user: &str, params: &[Value]) -> Outcome {
        self.ensure_profile(user).await;
        let data = self.content();
        let opp_id = params.first().and_then(Value::as_str).filter(|s| !s.trim().is_empty()).unwrap_or("wren");
        let adaptive = params.get(2).and_then(Value::as_bool).unwrap_or(false);
        let opp = data.find_opponent(opp_id).or_else(|| data.opponents.first());
        let (opp_name, tier, skill, colors, opp_deck, personality, twists) = if let Some(o) = opp {
            let name = o.get("name").and_then(Value::as_str).unwrap_or("Career Duelist").to_string();
            let tier = o.get("tier").and_then(Value::as_i64).unwrap_or(1);
            let tinfo = data.tier_info(tier);
            let skill = o
                .get("skill")
                .and_then(Value::as_i64)
                .or_else(|| tinfo.and_then(|t| t.get("skill").and_then(Value::as_i64)))
                .unwrap_or(2);
            let colors = o.get("colors").and_then(Value::as_str).unwrap_or("R").to_string();
            let deck = o
                .get("deck")
                .and_then(Value::as_str)
                .and_then(|f| data.resolve_deck(f))
                .unwrap_or_else(|| default_constructed_deck(&colors));
            let personality = o
                .get("personality")
                .filter(|v| v.is_object())
                .cloned()
                .unwrap_or_else(|| json!({"aggression": 20, "risk": 10, "patience": 0}));
            let twists = o.get("twists").or_else(|| tinfo.and_then(|t| t.get("twists"))).cloned();
            (name, tier, skill, colors, deck, personality, twists)
        } else {
            let (name, tier, skill, colors) = career_opponent_spec(opp_id);
            (
                name.to_string(),
                tier,
                skill,
                colors.to_string(),
                default_constructed_deck(colors),
                json!({"aggression": 20, "risk": 10, "patience": 0}),
                None,
            )
        };
        let key = user_key(user);
        if !self.opponent_tier_open(&key, &data.opponents, tier).await {
            return Outcome::error(NOT_AUTHORIZED, "Opponent tier is locked.");
        }
        let _ = colors;
        let eff_skill = if adaptive { 5 } else { skill };
        let player_deck = match self.resolve_player_deck(user, params.get(1), false).await {
            Ok(d) => d,
            Err(err) => return err,
        };
        let mut setup = json!({ "personality": personality });
        if let Some(tw) = twists.filter(|v| v.is_object()) {
            setup["opponent"] = tw;
        }
        let options = json!({
            "rollbackTurnsAllowed": false,
            "noPractice": true,
            "aiSkill": eff_skill,
            "career": {
                "user": user,
                "kind": "duel",
                "opponent": opp_id,
                "tier": tier,
            },
            "setup": setup,
        });
        let warm = crate::lobby::warm_from_decks([&opp_deck]);
        match self.launch_mode_match(
            user,
            &format!("{user} vs {opp_name}"),
            "Two Player Duel",
            "Constructed - Freeform",
            options,
            player_deck,
            vec![(opp_name, eff_skill, opp_deck)],
        ) {
            Ok((table_id, game_id)) => Outcome::Result(json!({
                "tableId": table_id,
                "gameId": game_id,
                "opponentId": opp_id,
                "warm": warm,
            })),
            Err(err) => err,
        }
    }

    async fn rpc_career_commander_play(&self, user: &str, params: &[Value]) -> Outcome {
        self.ensure_profile(user).await;
        let data = self.content();
        let opp_id = params.first().and_then(Value::as_str).filter(|s| !s.trim().is_empty()).unwrap_or("cmdr-ghalta");
        let adaptive = params.get(2).and_then(Value::as_bool).unwrap_or(false);
        let opp = data.find_commander_opponent(opp_id).or_else(|| data.commander_opponents.first());
        let (opp_name, tier, skill, opp_deck, personality, twists, pod_seats) = if let Some(o) = opp {
            let name = o.get("name").and_then(Value::as_str).unwrap_or("Commander Opponent").to_string();
            let tier = o.get("tier").and_then(Value::as_i64).unwrap_or(1);
            let tinfo = data.commander_tier_info(tier);
            let skill = o
                .get("skill")
                .and_then(Value::as_i64)
                .or_else(|| tinfo.and_then(|t| t.get("skill").and_then(Value::as_i64)))
                .unwrap_or(3);
            let colors = o.get("colors").and_then(Value::as_str).unwrap_or("G");
            let cover_cmdr =
                o.get("cover").and_then(|c| c.get("name")).and_then(Value::as_str).unwrap_or("Ghalta, Primal Hunger");
            let deck = o
                .get("deck")
                .and_then(Value::as_str)
                .and_then(|f| data.resolve_deck(f))
                .map(|d| ensure_deck_commander(d, cover_cmdr))
                .unwrap_or_else(|| default_commander_deck(cover_cmdr, colors));
            let personality = o
                .get("personality")
                .filter(|v| v.is_object())
                .cloned()
                .unwrap_or_else(|| json!({"aggression": 30, "risk": 15, "patience": 0}));
            let twists = o.get("twists").filter(|v| v.is_object()).cloned();
            let pod_decks = o.get("podDecks").and_then(Value::as_array).filter(|a| !a.is_empty());
            let pod_names = o.get("podNames").and_then(Value::as_array);
            let is_pod =
                pod_decks.is_some() || o.get("pod").and_then(Value::as_bool).unwrap_or_else(|| opp_id.contains("pod"));
            let pod_seats = if let Some(pdecks) = pod_decks {
                let mut seats = Vec::with_capacity(pdecks.len());
                for (idx, df) in pdecks.iter().enumerate() {
                    let sname = pod_names
                        .and_then(|ns| ns.get(idx))
                        .and_then(Value::as_str)
                        .filter(|s| !s.trim().is_empty())
                        .map(str::to_string)
                        .unwrap_or_else(|| format!("{name} Seat {}", idx + 1));
                    let sdeck = df
                        .as_str()
                        .and_then(|f| data.resolve_deck(f))
                        .unwrap_or_else(|| default_commander_deck(cover_cmdr, colors));
                    seats.push((sname, if adaptive { 5 } else { skill }, sdeck));
                }
                Some(seats)
            } else if is_pod {
                Some(Vec::new())
            } else {
                None
            };
            (name, tier, skill, deck, personality, twists, pod_seats)
        } else {
            let (name, commander_name, tier, skill, colors, is_pod) = commander_opponent_spec(opp_id);
            (
                name.to_string(),
                tier,
                skill,
                default_commander_deck(commander_name, colors),
                json!({"aggression": 30, "risk": 15, "patience": 0}),
                None,
                is_pod.then(Vec::new),
            )
        };
        let key = user_key(user);
        if !self.opponent_tier_open(&key, &data.commander_opponents, tier).await {
            return Outcome::error(NOT_AUTHORIZED, "Commander opponent tier is locked.");
        }
        let is_pod = pod_seats.is_some();
        let player_deck = match self.resolve_player_deck(user, params.get(1), true).await {
            Ok(d) => d,
            Err(err) => return err,
        };
        let eff_skill = if adaptive { 5 } else { skill };
        let ai_seats = match pod_seats {
            Some(seats) if !seats.is_empty() => seats,
            Some(_) => {
                let mut seats = vec![(opp_name.clone(), eff_skill, opp_deck)];
                for extra in data
                    .commander_opponents
                    .iter()
                    .filter(|o| o.get("id").and_then(Value::as_str) != Some(opp_id))
                    .take(2)
                {
                    let ename = extra.get("name").and_then(Value::as_str).unwrap_or("Pod Rival").to_string();
                    let ecolors = extra.get("colors").and_then(Value::as_str).unwrap_or("R");
                    let ecmdr = extra
                        .get("cover")
                        .and_then(|c| c.get("name"))
                        .and_then(Value::as_str)
                        .unwrap_or("Krenko, Mob Boss");
                    let edeck = extra
                        .get("deck")
                        .and_then(Value::as_str)
                        .and_then(|f| data.resolve_deck(f))
                        .map(|d| ensure_deck_commander(d, ecmdr))
                        .unwrap_or_else(|| default_commander_deck(ecmdr, ecolors));
                    seats.push((ename, eff_skill, edeck));
                }
                while seats.len() < 3 {
                    seats.push(("Krenko Mob Boss".into(), eff_skill, default_commander_deck("Krenko, Mob Boss", "R")));
                }
                seats
            }
            None => vec![(opp_name.clone(), eff_skill, opp_deck)],
        };
        let game_type = if is_pod { "Commander Free For All" } else { "Commander Two Player Duel" };
        let mut setup = json!({
            "pod": is_pod,
            "personality": personality,
        });
        if let Some(tw) = twists {
            setup["opponent"] = tw;
        }
        let options = json!({
            "rollbackTurnsAllowed": false,
            "noPractice": true,
            "startingLife": 40,
            "aiSkill": eff_skill,
            "attackOption": if is_pod { "MULTIPLE" } else { "" },
            "career": {
                "user": user,
                "kind": "commander",
                "opponent": opp_id,
                "tier": tier,
            },
            "setup": setup,
        });
        let warm = crate::lobby::warm_from_decks(ai_seats.iter().map(|(_, _, d)| d));
        match self.launch_mode_match(
            user,
            &format!("{user} vs {opp_name}"),
            game_type,
            "Constructed - Commander",
            options,
            player_deck,
            ai_seats,
        ) {
            Ok((table_id, game_id)) => Outcome::Result(json!({
                "tableId": table_id,
                "gameId": game_id,
                "opponentId": opp_id,
                "warm": warm,
            })),
            Err(err) => err,
        }
    }

    async fn rpc_campaign_play(&self, user: &str, params: &[Value]) -> Outcome {
        self.ensure_profile(user).await;
        let data = self.content();
        let campaign_id =
            params.first().and_then(Value::as_str).filter(|s| !s.trim().is_empty()).unwrap_or("five-paths");
        let node_id = params.get(1).and_then(Value::as_str).filter(|s| !s.trim().is_empty()).unwrap_or("white-1");
        let key = format!("campaign:{campaign_id}:{node_id}");

        let found = data.find_campaign_node(campaign_id, node_id);
        if let Some((camp, _chapter, node)) = found {
            let progress = self.load_campaign_progress(&user_key(user)).await;
            if !campaign_missing(camp, &data.campaigns, &progress).is_empty() {
                return Outcome::error(NOT_AUTHORIZED, "Campaign is locked.");
            }
            let empty_map = HashMap::new();
            let done = progress.get(campaign_id).unwrap_or(&empty_map);
            if !campaign_node_open(node, done) {
                return Outcome::error(NOT_AUTHORIZED, "Campaign node is locked.");
            }
        }
        if let Some((_camp, _chapter, node)) = found {
            if node.get("type").and_then(Value::as_str) == Some("trial") {
                if let Some(trial) = node.get("trial").filter(|v| v.is_object()) {
                    let mut puzzle = normalize_puzzle_file(trial);
                    if let Some(name) = node.get("name").and_then(Value::as_str) {
                        puzzle["name"] = json!(name);
                    }
                    let placeholder_you = placeholder_deck("Plains");
                    let placeholder_opp = placeholder_deck("Swamp");
                    let puzzle_name = puzzle.get("name").and_then(Value::as_str).unwrap_or("Trial").to_string();
                    let options = json!({
                        "rollbackTurnsAllowed": false,
                        "noPractice": true,
                        "aiSkill": 4,
                        "noAdvice": "Trials do not allow hints.",
                        "career": {
                            "user": user,
                            "kind": "trial",
                            "opponent": key,
                            "tier": 1,
                        },
                        "setup": {
                            "puzzle": puzzle,
                        },
                    });
                    return match self.launch_mode_match(
                        user,
                        &format!("Trial: {puzzle_name}"),
                        "Two Player Duel",
                        "Constructed - Freeform",
                        options,
                        placeholder_you,
                        vec![("Trial".into(), 4, placeholder_opp)],
                    ) {
                        Ok((table_id, game_id)) => Outcome::Result(json!({
                            "tableId": table_id,
                            "gameId": game_id,
                            "opponentId": key,
                            "mode": "careerCampaignPlay",
                            "warm": [],
                        })),
                        Err(err) => err,
                    };
                }
            }
        }
        let (title, game_type, deck_type, player_deck, ai_seats, opp_skill, wins_needed, twists) =
            if let Some((camp, chapter, node)) = found {
                let camp_name = camp.get("name").and_then(Value::as_str).unwrap_or(campaign_id);
                let node_name = node.get("name").and_then(Value::as_str).unwrap_or(node_id);
                let gtype = node
                    .get("gameType")
                    .and_then(Value::as_str)
                    .or_else(|| camp.get("gameType").and_then(Value::as_str))
                    .unwrap_or("Two Player Duel")
                    .to_string();
                let is_cmdr = gtype.to_ascii_lowercase().contains("commander");
                let dtype = node
                    .get("deckType")
                    .and_then(Value::as_str)
                    .or_else(|| camp.get("deckType").and_then(Value::as_str))
                    .unwrap_or(if is_cmdr { "Constructed - Commander" } else { "Constructed - Freeform" })
                    .to_string();
                let pdeck = node
                    .get("deck")
                    .and_then(Value::as_str)
                    .or_else(|| node.get("playerDeck").and_then(Value::as_str))
                    .or_else(|| chapter.get("deck").and_then(Value::as_str))
                    .and_then(|f| data.resolve_deck(f))
                    .unwrap_or_else(|| {
                        if is_cmdr {
                            default_commander_deck("Ghalta, Primal Hunger", "G")
                        } else {
                            default_constructed_deck(chapter.get("color").and_then(Value::as_str).unwrap_or("W"))
                        }
                    });
                let wins_needed = node
                    .get("winsNeeded")
                    .and_then(Value::as_i64)
                    .or_else(|| camp.get("winsNeeded").and_then(Value::as_i64))
                    .unwrap_or(1)
                    .max(1);
                let mut seats: Vec<(String, i64, Value)> = Vec::new();
                let mut first_skill = 4i64;
                let mut tw = None;
                if let Some(opp_obj) = node.get("opponent") {
                    let oname = opp_obj.get("name").and_then(Value::as_str).unwrap_or(node_name).to_string();
                    let oskill = opp_obj.get("skill").and_then(Value::as_i64).unwrap_or(4);
                    first_skill = oskill;
                    let odeck =
                        opp_obj.get("deck").and_then(Value::as_str).and_then(|f| data.resolve_deck(f)).unwrap_or_else(
                            || {
                                if is_cmdr {
                                    default_commander_deck("Ghalta, Primal Hunger", "G")
                                } else {
                                    default_constructed_deck("GW")
                                }
                            },
                        );
                    tw = opp_obj.get("twists").cloned();
                    seats.push((oname, oskill, odeck));
                }
                if let Some(extra_opps) = node.get("opponents").and_then(Value::as_array) {
                    for (idx, opp_obj) in extra_opps.iter().enumerate() {
                        let oname = opp_obj
                            .get("name")
                            .and_then(Value::as_str)
                            .map(str::to_string)
                            .unwrap_or_else(|| format!("{node_name} Rival {}", idx + 1));
                        let oskill = opp_obj.get("skill").and_then(Value::as_i64).unwrap_or(first_skill);
                        let odeck = opp_obj
                            .get("deck")
                            .and_then(Value::as_str)
                            .and_then(|f| data.resolve_deck(f))
                            .unwrap_or_else(|| {
                                if is_cmdr {
                                    default_commander_deck("Ghalta, Primal Hunger", "G")
                                } else {
                                    default_constructed_deck("GW")
                                }
                            });
                        seats.push((oname, oskill, odeck));
                    }
                }
                if seats.is_empty() {
                    seats.push((
                        node_name.to_string(),
                        first_skill,
                        if is_cmdr {
                            default_commander_deck("Ghalta, Primal Hunger", "G")
                        } else {
                            default_constructed_deck("GW")
                        },
                    ));
                }
                (format!("{camp_name}: {node_name}"), gtype, dtype, pdeck, seats, first_skill, wins_needed, tw)
            } else {
                let pdeck = match self.resolve_player_deck(user, None, false).await {
                    Ok(d) => d,
                    Err(err) => return err,
                };
                (
                    format!("Campaign: {campaign_id} ({node_id})"),
                    "Two Player Duel".into(),
                    "Constructed - Freeform".into(),
                    pdeck,
                    vec![(format!("Guildmage ({node_id})"), 4, default_constructed_deck("GW"))],
                    4,
                    1,
                    None,
                )
            };

        let is_cmdr = game_type.to_ascii_lowercase().contains("commander");
        let is_pod = ai_seats.len() > 1;
        let mut options = json!({
            "rollbackTurnsAllowed": false,
            "noPractice": true,
            "aiSkill": opp_skill,
            "career": {
                "user": user,
                "kind": "campaign",
                "opponent": key,
                "tier": 1,
            },
        });
        if wins_needed > 1 {
            options["winsNeeded"] = json!(wins_needed);
        }
        if is_cmdr {
            options["startingLife"] = json!(40);
        }
        if is_pod {
            options["attackOption"] = json!("MULTIPLE");
        }
        let mut setup = serde_json::Map::new();
        if is_pod {
            setup.insert("pod".into(), json!(true));
        }
        if let Some(tw) = twists.filter(|v| v.is_object()) {
            setup.insert("opponent".into(), tw);
        }
        if !setup.is_empty() {
            options["setup"] = Value::Object(setup);
        }
        let warm =
            crate::lobby::warm_from_decks(std::iter::once(&player_deck).chain(ai_seats.iter().map(|(_, _, d)| d)));
        match self.launch_mode_match(user, &title, &game_type, &deck_type, options, player_deck, ai_seats) {
            Ok((table_id, game_id)) => Outcome::Result(json!({
                "tableId": table_id,
                "gameId": game_id,
                "opponentId": format!("campaign:{campaign_id}:{node_id}"),
                "mode": "careerCampaignPlay",
                "warm": warm,
            })),
            Err(err) => err,
        }
    }

    fn launch_puzzle_table(&self, user: &str, ref_id: &str, mode: &str, puzzle: Value) -> Outcome {
        let placeholder_you = placeholder_deck("Plains");
        let placeholder_opp = placeholder_deck("Swamp");
        let puzzle_name = puzzle.get("name").and_then(Value::as_str).unwrap_or("Puzzle").to_string();
        let is_custom = ref_id.starts_with("puzzle:custom:");
        let mut options = json!({
            "rollbackTurnsAllowed": false,
            "noPractice": true,
            "aiSkill": 4,
            "noAdvice": "Puzzles do not allow hints.",
            "setup": {
                "puzzle": puzzle,
            },
        });
        if is_custom {
            options["noCareerPayout"] = json!(true);
        } else {
            options["career"] = json!({
                "user": user,
                "kind": "puzzle",
                "opponent": ref_id,
                "tier": 1,
            });
        }
        match self.launch_mode_match(
            user,
            &format!("Puzzle: {puzzle_name}"),
            "Two Player Duel",
            "Constructed - Freeform",
            options,
            placeholder_you,
            vec![("Puzzle".into(), 4, placeholder_opp)],
        ) {
            Ok((table_id, game_id)) => Outcome::Result(json!({
                "tableId": table_id,
                "gameId": game_id,
                "opponentId": ref_id,
                "mode": mode,
                "warm": [],
            })),
            Err(err) => err,
        }
    }

    async fn bump_puzzle_attempt(&self, key: &str, puzzle_id: &str) {
        let _ = sqlx::query(
            "INSERT INTO `puzzle_results` (`user`, `puzzle`, `attempts`, `solved_at`, `stars`) VALUES (?, ?, 1, NULL, 0) \
             ON CONFLICT(`user`, `puzzle`) DO UPDATE SET `attempts` = `attempts` + 1",
        )
        .bind(key)
        .bind(puzzle_id)
        .execute(&self.pool)
        .await;
    }

    async fn rpc_puzzle_play(&self, user: &str, params: &[Value]) -> Outcome {
        let key = user_key(user);
        self.ensure_profile(user).await;
        let data = self.content();
        let puzzle_id = params.first().and_then(Value::as_str).filter(|s| !s.trim().is_empty()).unwrap_or("first-bolt");
        let Some(raw_puzzle) = data.find_puzzle(puzzle_id) else {
            return Outcome::error(INVALID_PARAMS, "Unknown puzzle");
        };
        if !self.puzzle_is_open(&key, &data, puzzle_id).await {
            return Outcome::error(NOT_AUTHORIZED, "Puzzle is locked.");
        }
        let puzzle = normalize_puzzle_file(raw_puzzle);
        self.bump_puzzle_attempt(&key, puzzle_id).await;
        self.bump_solo_attempt("puzzle", puzzle_id, &key, now_ms()).await;
        self.launch_puzzle_table(user, &format!("puzzle:{puzzle_id}"), "careerPuzzlePlay", puzzle)
    }

    async fn rpc_daily_puzzle_play(&self, user: &str) -> Outcome {
        let key = user_key(user);
        self.ensure_profile(user).await;
        let data = self.content();
        let (day, _) = crate::career::utc_day_and_week(now_ms());
        let puzzle = data.daily_puzzle(&day).map(normalize_puzzle_file).unwrap_or_else(|| builtin_puzzle("first-bolt"));
        let ref_key = format!("daily:{day}");
        self.bump_puzzle_attempt(&key, &ref_key).await;
        self.bump_solo_attempt("daily-puzzle", &day, &key, now_ms()).await;
        self.launch_puzzle_table(user, &format!("puzzle:{ref_key}"), "careerDailyPuzzlePlay", puzzle)
    }

    async fn rpc_puzzle_file_play(&self, user: &str, params: &[Value]) -> Outcome {
        self.ensure_profile(user).await;
        let Some(raw) = params.first().filter(|v| v.is_object()) else {
            return Outcome::error(INVALID_PARAMS, "puzzle object is required");
        };
        let puzzle = normalize_puzzle_file(raw);
        let pid = raw
            .get("id")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
        self.launch_puzzle_table(user, &format!("puzzle:custom:{pid}"), "careerPuzzleFilePlay", puzzle)
    }

    async fn rpc_mined_puzzle_play(&self, user: &str, params: &[Value]) -> Outcome {
        let key = user_key(user);
        self.ensure_profile(user).await;
        let data = self.content();
        let puzzle_id = params.first().and_then(Value::as_str).filter(|s| !s.trim().is_empty()).unwrap_or("mined-1");
        let stored_from_solo = if let Some(solo) = self.solo_pool() {
            sqlx::query_scalar::<_, String>("SELECT `puzzle` FROM `mined_puzzles` WHERE `id` = ?")
                .bind(puzzle_id)
                .fetch_optional(&solo)
                .await
                .ok()
                .flatten()
                .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        } else {
            None
        };
        let Some(raw_puzzle) = stored_from_solo.as_ref().or_else(|| data.find_puzzle(puzzle_id)) else {
            return Outcome::error(INVALID_PARAMS, "Unknown puzzle");
        };
        let mut puzzle = normalize_puzzle_file(raw_puzzle);
        if puzzle.get("name").and_then(Value::as_str).is_none_or(|s| s.is_empty()) {
            puzzle["name"] = json!(format!("Mined Puzzle ({puzzle_id})"));
        }
        let ref_key = format!("mined:{puzzle_id}");
        self.bump_puzzle_attempt(&key, &ref_key).await;
        self.bump_solo_attempt("puzzle", puzzle_id, &key, now_ms()).await;
        self.launch_puzzle_table(user, &format!("puzzle:{ref_key}"), "careerMinedPuzzlePlay", puzzle)
    }

    async fn rpc_horde_play(&self, user: &str, params: &[Value]) -> Outcome {
        self.ensure_profile(user).await;
        let data = self.content();
        let horde_id = params.first().and_then(Value::as_str).filter(|s| !s.trim().is_empty()).unwrap_or("shamblers");
        let deck_file = params.get(1).and_then(Value::as_str).filter(|s| !s.trim().is_empty());
        let custom_deck = params.get(2);
        let endless = params.get(3).and_then(Value::as_bool).unwrap_or(false);
        let player_deck = match self.resolve_free_or_player_deck(user, custom_deck, deck_file).await {
            Ok(d) => d,
            Err(err) => return err,
        };
        let meta_is_commander = deck_file.is_some_and(|f| {
            data.meta_library.iter().any(|m| {
                m.get("file").and_then(Value::as_str) == Some(f)
                    && m.get("deckType")
                        .and_then(Value::as_str)
                        .is_some_and(|dt| dt.to_ascii_lowercase().contains("commander"))
            }) || f.to_ascii_lowercase().contains("commander")
        });
        let commander = deck_has_commanders(&player_deck) || meta_is_commander;
        let (horde_name, survive, flip, ramp_every, life, mut horde_deck) =
            if let Some(h) = data.find_horde(horde_id).or_else(|| data.hordes.first()) {
                let name = h.get("name").and_then(Value::as_str).unwrap_or("The Shambling Tide").to_string();
                let surv = if endless { 0 } else { h.get("survive").and_then(Value::as_i64).unwrap_or(8) };
                let flip = h.get("flip").and_then(Value::as_i64).unwrap_or(1);
                let ramp = h.get("rampEvery").and_then(Value::as_i64).unwrap_or(2);
                let life = h.get("life").and_then(Value::as_i64).unwrap_or(20);
                let deck = deck_from_horde_map(&name, h.get("deck"))
                    .unwrap_or_else(|| horde_encounter_spec(horde_id, endless).5);
                (name, surv, flip, ramp, life, deck)
            } else {
                let (name, surv, flip, ramp, life, deck) = horde_encounter_spec(horde_id, endless);
                (name.to_string(), surv, flip, ramp, life, deck)
            };
        if commander {
            if let Some(cards) = horde_deck.get_mut("cards").and_then(Value::as_array_mut) {
                for entry in cards.iter_mut() {
                    if let Some(amt) = entry.get("amount").and_then(Value::as_i64) {
                        entry["amount"] = json!(amt.saturating_mul(2));
                    }
                }
            }
        }
        let challenge_survive = if commander { (survive + 3).max(12) } else { survive };
        let eff_survive = if endless { 0 } else { challenge_survive };
        let eff_flip = if commander { flip + 1 } else { flip };
        let eff_life = if commander { life * 2 } else { life };
        let game_type = if commander { "Commander Two Player Duel" } else { "Two Player Duel" };
        let deck_type = if commander { "Constructed - Commander" } else { "Constructed - Freeform" };
        let options = json!({
            "rollbackTurnsAllowed": false,
            "noPractice": true,
            "startingLife": if commander { 40 } else { 20 },
            "aiSkill": 3,
            "career": {
                "user": user,
                "kind": "horde",
                "opponent": format!("horde:{horde_id}"),
                "tier": 1,
            },
            "setup": {
                "horde": {
                    "name": horde_name,
                    "survive": eff_survive,
                    "challengeSurvive": challenge_survive,
                    "flip": eff_flip,
                    "rampEvery": ramp_every,
                    "life": eff_life,
                    "playerLife": if commander { 40 } else { 20 },
                }
            },
        });
        let warm = crate::lobby::warm_from_decks([&horde_deck]);
        match self.launch_mode_match(
            user,
            &format!("Horde: {horde_name}"),
            game_type,
            deck_type,
            options,
            player_deck,
            vec![(horde_name, 3, horde_deck)],
        ) {
            Ok((table_id, game_id)) => Outcome::Result(json!({
                "tableId": table_id,
                "gameId": game_id,
                "opponentId": format!("horde:{horde_id}"),
                "mode": "careerHordePlay",
                "warm": warm,
            })),
            Err(err) => err,
        }
    }

    async fn rpc_archenemy_play(&self, user: &str, params: &[Value]) -> Outcome {
        self.ensure_profile(user).await;
        let data = self.content();
        let encounter_id =
            params.first().and_then(Value::as_str).filter(|s| !s.trim().is_empty()).unwrap_or("hunt-tyrant");
        let deck_file = params.get(1).and_then(Value::as_str).filter(|s| !s.trim().is_empty());
        let custom_deck = params.get(2);
        let plane_chase = params.get(3).and_then(Value::as_bool).unwrap_or(false);
        let player_deck = match self.resolve_free_or_player_deck(user, custom_deck, deck_file).await {
            Ok(d) => d,
            Err(err) => return err,
        };
        let enc = data.find_archenemy_encounter(encounter_id).or_else(|| data.archenemy_encounters.first());
        let commander = deck_has_commanders(&player_deck)
            || enc.and_then(|e| e.get("commander")).and_then(Value::as_bool).unwrap_or(false);
        let player_is_archenemy =
            enc.and_then(|e| e.get("mode")).and_then(Value::as_str).is_some_and(|m| m.eq_ignore_ascii_case("become"))
                || encounter_id.to_lowercase().contains("become");
        let boss_name = enc
            .and_then(|e| e.get("name"))
            .and_then(Value::as_str)
            .unwrap_or(if encounter_id == "nicol-bolas" { "Nicol Bolas" } else { encounter_id })
            .to_string();
        let archenemy_life =
            enc.and_then(|e| e.get("archenemyLife")).and_then(Value::as_i64).unwrap_or(if commander { 60 } else { 40 });
        let challenger_life = enc
            .and_then(|e| e.get("challengerLife"))
            .and_then(Value::as_i64)
            .unwrap_or(if commander { 40 } else { 20 });
        let schemes = if !data.schemes.is_empty() {
            Value::Array(data.schemes.clone())
        } else {
            json!([
                {
                    "name": "All Shall Smolder in My Wake",
                    "text": "Deal 3 damage to each opponent.",
                    "damageOpponents": 3,
                    "permanents": [],
                }
            ])
        };
        let mut ai_seats: Vec<(String, i64, Value)> = Vec::new();
        if let Some(seats) = enc.and_then(|e| e.get("seats")).and_then(Value::as_array) {
            for s in seats {
                let sname = s.get("name").and_then(Value::as_str).unwrap_or("Challenger").to_string();
                let sskill = s.get("skill").and_then(Value::as_i64).unwrap_or(5);
                let sdeck = s
                    .get("deck")
                    .and_then(Value::as_str)
                    .and_then(|f| data.resolve_deck(f))
                    .unwrap_or_else(|| default_constructed_deck("B"));
                ai_seats.push((sname, sskill, sdeck));
            }
        }
        if ai_seats.is_empty() {
            ai_seats = if player_is_archenemy {
                vec![
                    ("Challenger Gideon".into(), 5, default_constructed_deck("W")),
                    ("Challenger Jace".into(), 5, default_constructed_deck("U")),
                    ("Challenger Chandra".into(), 5, default_constructed_deck("R")),
                ]
            } else {
                vec![
                    (boss_name.clone(), 6, default_constructed_deck("B")),
                    ("Ally Gideon".into(), 5, default_constructed_deck("W")),
                    ("Ally Chandra".into(), 5, default_constructed_deck("R")),
                ]
            };
        }
        let game_type = if commander { "Commander Free For All" } else { "Free For All" };
        let deck_type = if commander { "Constructed - Commander" } else { "Constructed - Freeform" };
        let options = json!({
            "rollbackTurnsAllowed": false,
            "noPractice": true,
            "startingLife": challenger_life,
            "planeChase": plane_chase,
            "attackOption": "MULTIPLE",
            "aiSkill": ai_seats.first().map(|s| s.1).unwrap_or(6),
            "career": {
                "user": user,
                "kind": "archenemy",
                "opponent": format!("archenemy:{encounter_id}"),
                "tier": 2,
            },
            "setup": {
                "archenemy": {
                    "name": boss_name,
                    "playerIsArchenemy": player_is_archenemy,
                    "archenemyLife": archenemy_life,
                    "challengerLife": challenger_life,
                    "schemes": schemes,
                }
            },
        });
        let warm = crate::lobby::warm_from_decks(ai_seats.iter().map(|(_, _, d)| d));
        match self.launch_mode_match(
            user,
            &format!("Archenemy: {boss_name}"),
            game_type,
            deck_type,
            options,
            player_deck,
            ai_seats,
        ) {
            Ok((table_id, game_id)) => Outcome::Result(json!({
                "tableId": table_id,
                "gameId": game_id,
                "opponentId": format!("archenemy:{encounter_id}"),
                "mode": "careerArchenemyPlay",
                "warm": warm,
            })),
            Err(err) => err,
        }
    }

    async fn rpc_thg_play(&self, user: &str, params: &[Value]) -> Outcome {
        self.ensure_profile(user).await;
        let data = self.content();
        let pair_id = params.first().and_then(Value::as_str).filter(|s| !s.trim().is_empty()).unwrap_or("guild-clash");
        let partner_id =
            params.get(1).and_then(Value::as_str).filter(|s| !s.trim().is_empty()).unwrap_or("boros-vanguard");
        let deck_file = params.get(2).and_then(Value::as_str).filter(|s| !s.trim().is_empty());
        let custom_deck = params.get(3);
        let plane_chase = params.get(4).and_then(Value::as_bool).unwrap_or(false);
        let player_deck = match self.resolve_free_or_player_deck(user, custom_deck, deck_file).await {
            Ok(d) => d,
            Err(err) => return err,
        };
        let pair = data.find_thg_pair(pair_id).or_else(|| data.thg_pairs.first());
        let partner = data.find_thg_partner(partner_id).or_else(|| data.thg_partners.first());
        let commander = deck_has_commanders(&player_deck)
            || pair.and_then(|p| p.get("commander")).and_then(Value::as_bool).unwrap_or(false);
        let partner_name =
            partner.and_then(|p| p.get("name")).and_then(Value::as_str).unwrap_or(partner_id).to_string();
        let partner_skill = partner.and_then(|p| p.get("skill")).and_then(Value::as_i64).unwrap_or(6);
        let partner_deck = partner
            .and_then(|p| p.get("deck"))
            .and_then(Value::as_str)
            .and_then(|f| data.resolve_deck(f))
            .unwrap_or_else(|| default_constructed_deck("W"));
        let pair_name = pair.and_then(|p| p.get("name")).and_then(Value::as_str).unwrap_or(pair_id).to_string();
        let team_life =
            pair.and_then(|p| p.get("teamLife")).and_then(Value::as_i64).unwrap_or(if commander { 40 } else { 30 });
        let mut ai_seats = vec![(partner_name.clone(), partner_skill, partner_deck)];
        if let Some(enemies) = pair.and_then(|p| p.get("enemies")).and_then(Value::as_array) {
            for e in enemies.iter().take(2) {
                let ename = e.get("name").and_then(Value::as_str).unwrap_or("Enemy").to_string();
                let eskill = e.get("skill").and_then(Value::as_i64).unwrap_or(5);
                let edeck = e
                    .get("deck")
                    .and_then(Value::as_str)
                    .and_then(|f| data.resolve_deck(f))
                    .unwrap_or_else(|| default_constructed_deck("G"));
                ai_seats.push((ename, eskill, edeck));
            }
        }
        while ai_seats.len() < 3 {
            ai_seats.push(("Guild Champion".into(), 5, default_constructed_deck("U")));
        }
        let game_type = if commander { "Commander Free For All" } else { "Two Headed Giant Duel" };
        let deck_type = if commander { "Constructed - Commander" } else { "Constructed - Freeform" };
        let options = json!({
            "rollbackTurnsAllowed": false,
            "noPractice": true,
            "startingLife": team_life,
            "planeChase": plane_chase,
            "allyTeams": [0, 0, 1, 1],
            "aiSkill": partner_skill,
            "career": {
                "user": user,
                "kind": "thg",
                "opponent": format!("thg:{pair_id}"),
                "tier": 2,
            },
            "setup": {
                "thg": {
                    "name": pair_name,
                    "partnerName": partner_name,
                    "teamLife": team_life,
                    "commander": commander,
                }
            },
        });
        let warm = crate::lobby::warm_from_decks(ai_seats.iter().map(|(_, _, d)| d));
        match self.launch_mode_match(
            user,
            &format!("Two-Headed Giant: {pair_name}"),
            game_type,
            deck_type,
            options,
            player_deck,
            ai_seats,
        ) {
            Ok((table_id, game_id)) => Outcome::Result(json!({
                "tableId": table_id,
                "gameId": game_id,
                "opponentId": format!("thg:{pair_id}"),
                "mode": "careerThgPlay",
                "warm": warm,
            })),
            Err(err) => err,
        }
    }

    async fn rpc_challenge_play(&self, user: &str, params: &[Value]) -> Outcome {
        let key = user_key(user);
        self.ensure_profile(user).await;
        let data = self.content();
        let now = now_ms();
        let (_, week) = crate::career::utc_day_and_week(now);
        let deck_file = params.first().and_then(Value::as_str).filter(|s| !s.trim().is_empty());
        let custom_deck = params.get(1).filter(|v| v.is_object());
        let free_deck = deck_file.is_some() || custom_deck.is_some();
        let ch = data.weekly_challenge(&week);
        let (ch_name, default_player_deck, opp_name, opp_skill, opp_deck, twists) = if let Some(c) = ch {
            let name = c.get("name").and_then(Value::as_str).unwrap_or("Weekly Trial").to_string();
            let pdeck = c
                .get("playerDeck")
                .and_then(Value::as_str)
                .and_then(|f| data.resolve_deck(f))
                .unwrap_or_else(|| self.data_fallback_deck(false));
            let opp = c.get("opponent");
            let oname = opp.and_then(|o| o.get("name")).and_then(Value::as_str).unwrap_or("Trial Warden").to_string();
            let oskill = opp.and_then(|o| o.get("skill")).and_then(Value::as_i64).unwrap_or(6);
            let odeck = opp
                .and_then(|o| o.get("deck"))
                .and_then(Value::as_str)
                .and_then(|f| data.resolve_deck(f))
                .unwrap_or_else(|| self.data_fallback_deck(false));
            let tw = opp.and_then(|o| o.get("twists")).cloned();
            (name, pdeck, oname, oskill, odeck, tw)
        } else {
            (
                format!("Weekly Trial ({week})"),
                self.data_fallback_deck(false),
                "Trial Warden".into(),
                6,
                self.data_fallback_deck(false),
                None,
            )
        };
        let player_deck = if free_deck {
            match self.resolve_free_or_player_deck(user, custom_deck, deck_file).await {
                Ok(d) => d,
                Err(err) => return err,
            }
        } else {
            let _ = sqlx::query(
                "INSERT INTO `challenge_results` (`user`, `week`, `attempts`, `won`, `best_turns`, `best_life`, `at`) \
                 VALUES (?, ?, 1, 0, NULL, NULL, ?) \
                 ON CONFLICT(`user`, `week`) DO UPDATE SET `attempts` = `attempts` + 1, `at` = excluded.`at`",
            )
            .bind(&key)
            .bind(&week)
            .bind(now)
            .execute(&self.pool)
            .await;
            self.bump_solo_attempt("weekly-challenge", &week, &key, now).await;
            default_player_deck
        };
        let commander = free_deck && deck_has_commanders(&player_deck);
        let game_type = if commander { "Commander Two Player Duel" } else { "Two Player Duel" };
        let deck_type = if commander { "Constructed - Commander" } else { "Constructed - Freeform" };
        let mut options = json!({
            "rollbackTurnsAllowed": false,
            "noPractice": true,
            "aiSkill": opp_skill,
            "career": {
                "user": user,
                "kind": if free_deck { "challenge-free" } else { "challenge" },
                "opponent": format!("challenge:{week}"),
                "tier": 2,
            },
        });
        if commander {
            options["startingLife"] = json!(40);
        }
        if let Some(tw) = twists.filter(|v| v.is_object()) {
            options["setup"] = json!({ "opponent": tw });
        }
        let warm = crate::lobby::warm_from_decks([&opp_deck]);
        match self.launch_mode_match(
            user,
            &format!("Weekly Trial: {ch_name}"),
            game_type,
            deck_type,
            options,
            player_deck,
            vec![(opp_name, opp_skill, opp_deck)],
        ) {
            Ok((table_id, game_id)) => Outcome::Result(json!({
                "tableId": table_id,
                "gameId": game_id,
                "opponentId": format!("challenge:{week}"),
                "mode": "careerChallengePlay",
                "warm": warm,
            })),
            Err(err) => err,
        }
    }

    async fn rpc_gauntlet_play(&self, user: &str) -> Outcome {
        let key = user_key(user);
        self.ensure_profile(user).await;
        let data = self.content();
        let plan = match crate::gauntlet::plan_for_play(&self.pool, &data, &key).await {
            Ok(pl) => pl,
            Err(msg) => return Outcome::error(INVALID_PARAMS, msg),
        };
        let run_prefix = format!("gauntlet:{}", plan.run_id);
        if self.has_active_run_table(user, &run_prefix) {
            return Outcome::error(INVALID_PARAMS, "Finish your active Gauntlet match first.");
        }
        let opponent_ref = match plan.node_id.as_deref() {
            Some(nid) => format!("{run_prefix}:{nid}"),
            None => run_prefix,
        };
        let commander = plan.commander.is_some();
        let boss_deck = if let Some(rid) = plan.boss.deck_spec.strip_prefix("roster:") {
            data.find_opponent(rid)
                .and_then(|o| o.get("deck").and_then(Value::as_str))
                .and_then(|f| data.resolve_deck(f))
        } else {
            data.resolve_deck(&format!("campaigns/decks/{}", plan.boss.deck_spec))
                .or_else(|| data.resolve_deck(&plan.boss.deck_spec))
        }
        .unwrap_or_else(|| default_limited_deck(if plan.boss_number % 2 == 0 { "B" } else { "G" }));
        let mut setup = serde_json::Map::new();
        if let Some(tw) = plan.boss.twists.filter(|v| v.is_object()) {
            setup.insert("opponent".into(), tw);
        }
        if let Some(tw) = plan.player_twists.filter(|v| v.is_object()) {
            setup.insert("you".into(), tw);
        }
        let mut options = json!({
            "rollbackTurnsAllowed": false,
            "noPractice": true,
            "limited": !commander,
            "planeChase": plan.plane_chase,
            "aiSkill": plan.boss.skill,
            "career": {
                "user": user,
                "kind": "gauntlet",
                "opponent": opponent_ref,
                "tier": plan.boss_number,
            },
        });
        if commander {
            options["startingLife"] = json!(40);
        }
        if !setup.is_empty() {
            options["setup"] = Value::Object(setup);
        }
        let game_type = if commander { "Freeform Commander Two Player Duel" } else { "Two Player Duel" };
        let deck_type = if commander { "Variant Magic - Freeform Unlimited Commander" } else { "Limited" };
        let warm = crate::lobby::warm_from_decks([&plan.player_deck, &boss_deck]);
        match self.launch_mode_match(
            user,
            &format!("Gauntlet {}: {user} vs {}", plan.boss_number, plan.boss.name),
            game_type,
            deck_type,
            options,
            plan.player_deck,
            vec![(plan.boss.name, plan.boss.skill, boss_deck)],
        ) {
            Ok((table_id, game_id)) => Outcome::Result(json!({
                "tableId": table_id,
                "gameId": game_id,
                "opponentId": opponent_ref,
                "warm": warm,
            })),
            Err(err) => err,
        }
    }

    async fn rpc_limited_play(&self, user: &str, catalog: Option<&Catalog>) -> Outcome {
        let key = user_key(user);
        self.ensure_profile(user).await;
        let Some((run_id, wins, losses, data)) = self.active_limited_run(&key).await else {
            return Outcome::error(INVALID_PARAMS, "No active Career Limited run");
        };
        if self.has_active_run_table(user, &format!("limited:{run_id}")) {
            return Outcome::error(INVALID_PARAMS, "Finish your active Limited match first.");
        }
        if let Err(err) = validate_limited_deck(&data, &data.deck) {
            return err;
        }
        let kind = data.kind;
        let set_code = data.set_code;
        let stored_deck = limited_deck_as_wire(&data.deck, &set_code);
        let player_deck = stored_deck;
        let opp_name = format!("{set_code} Drafter {}", wins + 1);
        let opp_deck = if let Some(cat) = catalog {
            if let Ok((info, pool)) = cat.booster_pool(&set_code).await {
                let mut hasher = std::collections::hash_map::DefaultHasher::new();
                use std::hash::{Hash, Hasher};
                run_id.hash(&mut hasher);
                wins.hash(&mut hasher);
                losses.hash(&mut hasher);
                let mut rng = SeededRng::new(hasher.finish());
                let pack_count = if kind == "draft" { 3 } else { 6 };
                let mut opp_pool = Vec::new();
                for _ in 0..pack_count {
                    opp_pool.extend(generate_booster(&info, &pool, &mut rng));
                }
                let built = crate::limited::auto_build_limited_deck(&opp_pool, &set_code, &mut rng);
                let mut counts: std::collections::BTreeMap<(String, String, String), i64> =
                    std::collections::BTreeMap::new();
                for c in &built.main {
                    *counts.entry((c.name.clone(), c.set_code.clone(), c.card_number.clone())).or_insert(0) += 1;
                }
                let cards: Vec<Value> = counts
                    .into_iter()
                    .map(|((name, sc, cn), amount)| {
                        json!({"cardName": name, "setCode": sc, "cardNumber": cn, "amount": amount})
                    })
                    .collect();
                if cards.is_empty() {
                    default_limited_deck(if wins % 2 == 0 { "R" } else { "W" })
                } else {
                    json!({"name": format!("{set_code} Limited"), "cards": cards, "sideboard": []})
                }
            } else {
                default_limited_deck(if wins % 2 == 0 { "R" } else { "W" })
            }
        } else {
            default_limited_deck(if wins % 2 == 0 { "R" } else { "W" })
        };
        let options = json!({
            "rollbackTurnsAllowed": false,
            "noPractice": true,
            "limited": true,
            "aiSkill": 5,
            "career": {
                "user": user,
                "kind": "limited",
                "opponent": format!("limited:{run_id}"),
                "tier": 1,
            },
        });
        let warm = crate::lobby::warm_from_decks([&player_deck, &opp_deck]);
        match self.launch_mode_match(
            user,
            &format!("Career Limited ({set_code}): {user} vs {opp_name}"),
            "Two Player Duel",
            "Limited",
            options,
            player_deck,
            vec![(opp_name, 5, opp_deck)],
        ) {
            Ok((table_id, game_id)) => Outcome::Result(json!({
                "tableId": table_id,
                "gameId": game_id,
                "opponentId": format!("limited:{run_id}"),
                "warm": warm,
            })),
            Err(err) => err,
        }
    }
}

fn normalize_career_rarity(rarity: &str, name: &str) -> &'static str {
    const BASICS: &[&str] = &[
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
    if BASICS.contains(&name) {
        return "land";
    }
    match rarity.to_ascii_uppercase().as_str() {
        "LAND" => "land",
        "UNCOMMON" => "uncommon",
        "RARE" | "SPECIAL" | "BONUS" => "rare",
        "MYTHIC" => "mythic",
        _ => "common",
    }
}

fn campaign_boss_of(chapter: &Value) -> Option<&Value> {
    let nodes = chapter.get("nodes").and_then(Value::as_array)?;
    nodes.iter().find(|n| n.get("boss").and_then(Value::as_bool).unwrap_or(false)).or_else(|| nodes.last())
}

fn campaign_bosses(camp: &Value, done: &HashMap<String, String>) -> i64 {
    let Some(chapters) = camp.get("chapters").and_then(Value::as_array) else { return 0 };
    let mut count = 0i64;
    for ch in chapters {
        if let Some(boss_id) = campaign_boss_of(ch).and_then(|b| b.get("id").and_then(Value::as_str)) {
            if done.contains_key(boss_id) {
                count += 1;
            }
        }
    }
    count
}

fn campaign_finished(camp: &Value, done: &HashMap<String, String>) -> bool {
    let Some(chapters) = camp.get("chapters").and_then(Value::as_array).filter(|c| !c.is_empty()) else {
        return false;
    };
    for ch in chapters {
        if let Some(nodes) = ch.get("nodes").and_then(Value::as_array) {
            for n in nodes {
                let nid = n.get("id").and_then(Value::as_str).unwrap_or("");
                if !done.contains_key(nid) {
                    return false;
                }
            }
        }
    }
    true
}

fn campaign_missing(camp: &Value, all: &[Value], progress: &HashMap<String, HashMap<String, String>>) -> Vec<String> {
    let mut missing = Vec::new();
    let Some(reqs) = camp.get("requires").and_then(Value::as_array) else { return missing };
    let empty = HashMap::new();
    for req in reqs {
        let Some(req_str) = req.as_str() else { continue };
        let mut held = false;
        for alt in req_str.split('|') {
            let (id, needed) = match alt.split_once('@') {
                Some((i, n)) => (i.trim(), n.trim().parse::<i64>().ok()),
                None => (alt.trim(), None),
            };
            let Some(other) = all.iter().find(|c| c.get("id").and_then(Value::as_str) == Some(id)) else {
                continue;
            };
            let other_done = progress.get(id).unwrap_or(&empty);
            let ok = match needed {
                Some(n) => campaign_bosses(other, other_done) >= n,
                None => campaign_finished(other, other_done),
            };
            if ok {
                held = true;
                break;
            }
        }
        if !held {
            missing.push(req_str.to_string());
        }
    }
    missing
}

fn campaign_node_open(node: &Value, done: &HashMap<String, String>) -> bool {
    let Some(reqs) = node.get("requires").and_then(Value::as_array) else { return true };
    for req in reqs {
        let Some(req_str) = req.as_str() else { continue };
        match req_str.split_once(':') {
            Some((id, choice)) => {
                if done.get(id).map(String::as_str) != Some(choice) {
                    return false;
                }
            }
            None => {
                if !done.contains_key(req_str) {
                    return false;
                }
            }
        }
    }
    true
}

fn deck_has_cards(deck: &Value) -> bool {
    deck.get("cards").and_then(Value::as_array).is_some_and(|a| !a.is_empty())
}

fn deck_section_count(deck: &Value, section: &str) -> i64 {
    deck.get(section)
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .map(|item| {
                    if item.is_string() {
                        1
                    } else {
                        item.get("amount").or_else(|| item.get("count")).and_then(Value::as_i64).unwrap_or(1).max(0)
                    }
                })
                .sum()
        })
        .unwrap_or(0)
}

fn deck_has_commanders(deck: &Value) -> bool {
    if deck.get("commanders").and_then(Value::as_array).is_some_and(|a| !a.is_empty()) {
        return true;
    }
    // Wire/XMage Commander decks put 98-99 cards in `cards` and 1-2 commanders in `sideboard` (`CareerHordes.java`).
    let main_count = deck_section_count(deck, "cards");
    let sb_count = deck_section_count(deck, "sideboard");
    main_count >= 98 && (1..=2).contains(&sb_count)
}

fn ensure_deck_commander(mut deck: Value, fallback_cmdr: &str) -> Value {
    let has_cmdr = deck.get("commanders").and_then(Value::as_array).is_some_and(|a| !a.is_empty())
        || deck.get("sideboard").and_then(Value::as_array).is_some_and(|a| !a.is_empty());
    if !has_cmdr {
        deck["commanders"] = json!([{"cardName": fallback_cmdr, "amount": 1}]);
    }
    deck
}

fn deck_from_horde_map(name: &str, deck_val: Option<&Value>) -> Option<Value> {
    let map = deck_val?.as_object()?;
    if map.is_empty() {
        return None;
    }
    let cards: Vec<Value> = map
        .iter()
        .filter_map(|(card_name, count)| {
            let n = count.as_i64()?;
            (n > 0).then(|| json!({"cardName": card_name, "amount": n}))
        })
        .collect();
    if cards.is_empty() {
        return None;
    }
    Some(json!({
        "name": name,
        "cards": cards,
        "sideboard": [],
    }))
}

fn deck_from_counts(name: &str, counts: &[(&str, u32)], commanders: &[&str]) -> Value {
    let cards: Vec<Value> = counts.iter().map(|(c, n)| json!({"cardName": c, "amount": n})).collect();
    let cmdrs: Vec<Value> = commanders.iter().map(|c| json!({"cardName": c, "amount": 1})).collect();
    let mut obj = json!({
        "name": name,
        "cards": cards,
        "sideboard": [],
    });
    if !cmdrs.is_empty() {
        obj["commanders"] = Value::Array(cmdrs);
    }
    obj
}

fn placeholder_deck(basic_land: &str) -> Value {
    deck_from_counts("Puzzle Placeholder", &[(basic_land, 60)], &[])
}

fn default_constructed_deck(colors: &str) -> Value {
    match colors {
        "W" | "WU" => deck_from_counts(
            "White Vanguard",
            &[
                ("Plains", 24),
                ("Savannah Lions", 4),
                ("White Knight", 4),
                ("Serra Angel", 4),
                ("Pacifism", 4),
                ("Swords to Plowshares", 4),
                ("Youthful Valkyrie", 4),
                ("Elite Vanguard", 4),
                ("Raise the Alarm", 4),
                ("Glorious Anthem", 4),
            ],
            &[],
        ),
        "U" => deck_from_counts(
            "Azure Tempo",
            &[
                ("Island", 24),
                ("Wind Drake", 4),
                ("Phantom Monster", 4),
                ("Air Elemental", 4),
                ("Counterspell", 4),
                ("Unsummon", 4),
                ("Opt", 4),
                ("Divination", 4),
                ("Cloudkin Seer", 4),
                ("Merfolk Looter", 4),
            ],
            &[],
        ),
        "B" | "WB" | "BG" => deck_from_counts(
            "Shadow Legion",
            &[
                ("Swamp", 24),
                ("Walking Corpse", 4),
                ("Diregraf Ghoul", 4),
                ("Vampire Nighthawk", 4),
                ("Zombie Goliath", 4),
                ("Doom Blade", 4),
                ("Murder", 4),
                ("Sign in Blood", 4),
                ("Duress", 4),
                ("Gravedigger", 4),
            ],
            &[],
        ),
        "G" | "GW" => deck_from_counts(
            "Verdant Stompy",
            &[
                ("Forest", 24),
                ("Llanowar Elves", 4),
                ("Elvish Mystic", 4),
                ("Grizzly Bears", 4),
                ("Leatherback Baloth", 4),
                ("Giant Growth", 4),
                ("Rampant Growth", 4),
                ("Craw Wurm", 4),
                ("Elvish Visionary", 4),
                ("Overrun", 4),
            ],
            &[],
        ),
        _ => deck_from_counts(
            "Ember Aggro",
            &[
                ("Mountain", 24),
                ("Raging Goblin", 4),
                ("Goblin Piker", 4),
                ("Monastery Swiftspear", 4),
                ("Hill Giant", 4),
                ("Shivan Dragon", 4),
                ("Lightning Bolt", 4),
                ("Shock", 4),
                ("Lava Spike", 4),
                ("Searing Spear", 4),
            ],
            &[],
        ),
    }
}

fn default_limited_deck(color: &str) -> Value {
    match color {
        "W" => deck_from_counts(
            "Limited White",
            &[("Plains", 17), ("Savannah Lions", 6), ("Serra Angel", 5), ("Pacifism", 6), ("Elite Vanguard", 6)],
            &[],
        ),
        "B" => deck_from_counts(
            "Limited Black",
            &[("Swamp", 17), ("Walking Corpse", 6), ("Vampire Nighthawk", 5), ("Doom Blade", 6), ("Gravedigger", 6)],
            &[],
        ),
        "G" => deck_from_counts(
            "Limited Green",
            &[("Forest", 17), ("Llanowar Elves", 6), ("Grizzly Bears", 6), ("Giant Growth", 6), ("Craw Wurm", 5)],
            &[],
        ),
        _ => deck_from_counts(
            "Limited Red",
            &[("Mountain", 17), ("Raging Goblin", 6), ("Goblin Piker", 6), ("Lightning Bolt", 6), ("Hill Giant", 5)],
            &[],
        ),
    }
}

fn default_commander_deck(commander: &str, colors: &str) -> Value {
    let basic = match colors {
        "U" => "Island",
        "W" => "Plains",
        "B" | "BG" => "Swamp",
        "G" => "Forest",
        _ => "Mountain",
    };
    let creatures: &[(&str, u32)] = match colors {
        "U" => &[("Wind Drake", 15), ("Air Elemental", 15), ("Unsummon", 15), ("Opt", 15)],
        "B" | "BG" => &[("Walking Corpse", 15), ("Vampire Nighthawk", 15), ("Doom Blade", 15), ("Sign in Blood", 15)],
        "G" => &[("Llanowar Elves", 15), ("Grizzly Bears", 15), ("Giant Growth", 15), ("Craw Wurm", 15)],
        _ => &[("Raging Goblin", 15), ("Goblin Piker", 15), ("Lightning Bolt", 15), ("Shock", 15)],
    };
    let mut list: Vec<(&str, u32)> = vec![(basic, 37), ("Sol Ring", 1), ("Arcane Signet", 1)];
    list.extend_from_slice(creatures);
    deck_from_counts(&format!("{commander} Commander"), &list, &[commander])
}

fn career_opponent_spec(id: &str) -> (&'static str, i64, i64, &'static str) {
    match id {
        "wren" => ("Wren of the Hedgerow", 1, 2, "GW"),
        "odo" => ("Brother Odo", 1, 2, "WB"),
        "opp-1" => ("Apprentice Pyromancer", 1, 2, "R"),
        "opp-2" => ("Journeyman Tactician", 2, 4, "U"),
        "opp-3" => ("Champion Stalker", 3, 6, "B"),
        _ => ("Career Duelist", 1, 3, "R"),
    }
}

fn commander_opponent_spec(id: &str) -> (&'static str, &'static str, i64, i64, &'static str, bool) {
    match id {
        "cmd-1" => ("Archmage Talrand", "Talrand, Sky Summoner", 1, 3, "U", false),
        "cmd-2" | "cmdr-tin-street" => ("Krenko Mob Boss", "Krenko, Mob Boss", 1, 3, "R", false),
        "cmd-3" => ("Meren of Clan Nel Toth", "Meren of Clan Nel Toth", 2, 4, "BG", false),
        "cmdr-ghalta" => ("Bram & Ghalta", "Ghalta, Primal Hunger", 1, 3, "G", false),
        _ if id.contains("pod") => ("Pod Champion", "Talrand, Sky Summoner", 2, 4, "U", true),
        _ => ("Archmage Talrand", "Talrand, Sky Summoner", 1, 3, "U", false),
    }
}

fn builtin_puzzle(puzzle_id: &str) -> Value {
    match puzzle_id {
        "two-bears" => json!({
            "name": "Two Bears",
            "text": "Your opponent is at 4 life. Win this turn.",
            "goal": "win",
            "opponentFirst": false,
            "you": {"life": 20, "hand": [], "battlefield": [{"name": "Grizzly Bears", "tapped": false}, {"name": "Grizzly Bears", "tapped": false}], "graveyard": [], "library": []},
            "opponent": {"life": 4, "hand": [], "battlefield": [], "graveyard": [], "library": []},
        }),
        "grow" => json!({
            "name": "Room to Grow",
            "text": "Your opponent is at 6 life. Win this turn.",
            "goal": "win",
            "opponentFirst": false,
            "you": {"life": 20, "hand": ["Giant Growth"], "battlefield": [{"name": "Grizzly Bears", "tapped": false}, {"name": "Grizzly Bears", "tapped": false}, {"name": "Forest", "tapped": false}], "graveyard": [], "library": []},
            "opponent": {"life": 6, "hand": [], "battlefield": [], "graveyard": [], "library": []},
        }),
        "over-the-wall" => json!({
            "name": "Over the Wall",
            "text": "Your opponent is at 5 life behind a wall. Win this turn.",
            "goal": "win",
            "opponentFirst": false,
            "you": {"life": 20, "hand": ["Giant Growth"], "battlefield": [{"name": "Wind Drake", "tapped": false}, {"name": "Forest", "tapped": false}], "graveyard": [], "library": []},
            "opponent": {"life": 5, "hand": [], "battlefield": [{"name": "Wall of Wood", "tapped": false}], "graveyard": [], "library": []},
        }),
        "clear-the-way" => json!({
            "name": "Clear the Way",
            "text": "Your opponent is at 3 life with a blocker. Win this turn.",
            "goal": "win",
            "opponentFirst": false,
            "you": {"life": 20, "hand": ["Shock"], "battlefield": [{"name": "Hill Giant", "tapped": false}, {"name": "Mountain", "tapped": false}], "graveyard": [], "library": []},
            "opponent": {"life": 3, "hand": [], "battlefield": [{"name": "Grizzly Bears", "tapped": false}], "graveyard": [], "library": []},
        }),
        _ => json!({
            "name": "Lethal Spark",
            "text": "Your opponent is at 3 life. Win this turn.",
            "goal": "win",
            "opponentFirst": false,
            "you": {"life": 20, "hand": ["Lightning Bolt"], "battlefield": [{"name": "Mountain", "tapped": false}], "graveyard": [], "library": []},
            "opponent": {"life": 3, "hand": [], "battlefield": [], "graveyard": [], "library": []},
        }),
    }
}

fn normalize_puzzle_file(raw: &Value) -> Value {
    let src = raw.get("spec").filter(|v| v.is_object()).unwrap_or(raw);
    if src.get("you").is_some_and(Value::is_object) && src.get("opponent").is_some_and(Value::is_object) {
        let mut out = src.clone();
        if out.get("goal").is_none() {
            out["goal"] = json!(src.get("objective").and_then(Value::as_str).unwrap_or("win"));
        }
        return out;
    }
    json!({
        "name": src.get("name").and_then(Value::as_str).unwrap_or("Custom Puzzle"),
        "text": src.get("text").and_then(Value::as_str).unwrap_or("Win this turn."),
        "goal": src.get("goal").or_else(|| src.get("objective")).and_then(Value::as_str).unwrap_or("win"),
        "opponentFirst": src.get("opponentFirst").and_then(Value::as_bool).unwrap_or(false),
        "you": {
            "life": src.get("playerLife").and_then(Value::as_i64).unwrap_or(20),
            "hand": src.get("playerHand").cloned().unwrap_or_else(|| json!([])),
            "battlefield": src.get("playerBattlefield").cloned().unwrap_or_else(|| json!([])),
            "graveyard": src.get("playerGraveyard").cloned().unwrap_or_else(|| json!([])),
            "library": src.get("playerLibrary").cloned().unwrap_or_else(|| json!([])),
        },
        "opponent": {
            "life": src.get("opponentLife").and_then(Value::as_i64).unwrap_or(20),
            "hand": src.get("opponentHand").cloned().unwrap_or_else(|| json!([])),
            "battlefield": src.get("opponentBattlefield").cloned().unwrap_or_else(|| json!([])),
            "graveyard": src.get("opponentGraveyard").cloned().unwrap_or_else(|| json!([])),
            "library": src.get("opponentLibrary").cloned().unwrap_or_else(|| json!([])),
        },
    })
}

fn horde_encounter_spec(horde_id: &str, endless: bool) -> (&'static str, i64, i64, i64, i64, Value) {
    let base_survive = if endless { 999 } else { 8 };
    match horde_id {
        "goblin-rush" => (
            "Goblin Rush",
            if endless { 999 } else { 7 },
            2,
            3,
            20,
            deck_from_counts(
                "Goblin Rush",
                &[("Raging Goblin", 16), ("Goblin Piker", 14), ("Goblin Raider", 10), ("Krenko, Mob Boss", 2)],
                &[],
            ),
        ),
        "elf-stampede" => (
            "Elf Stampede",
            if endless { 999 } else { 10 },
            1,
            2,
            25,
            deck_from_counts(
                "Elf Stampede",
                &[("Llanowar Elves", 14), ("Elvish Mystic", 12), ("Elvish Visionary", 12), ("Craw Wurm", 4)],
                &[],
            ),
        ),
        _ => (
            "The Shambling Tide",
            base_survive,
            1,
            2,
            20,
            deck_from_counts(
                "The Shambling Tide",
                &[("Walking Corpse", 16), ("Diregraf Ghoul", 12), ("Gravedigger", 8), ("Zombie Goliath", 6)],
                &[],
            ),
        ),
    }
}

async fn ensure_columns(pool: &SqlitePool, table: &str, columns: &[(&str, &str)]) -> anyhow::Result<()> {
    let rows = sqlx::query(&format!("PRAGMA table_info(`{table}`)")).fetch_all(pool).await?;
    let existing: std::collections::HashSet<String> =
        rows.iter().filter_map(|r| r.try_get::<String, _>(1).ok()).collect();
    for (col, spec) in columns {
        if !existing.contains(*col) {
            sqlx::query(&format!("ALTER TABLE `{table}` ADD COLUMN `{col}` {spec}")).execute(pool).await?;
        }
    }
    Ok(())
}

async fn migrate_legacy_career_profile(pool: &SqlitePool) -> anyhow::Result<()> {
    let legacy: Option<i64> =
        sqlx::query_scalar("SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'career_profile'")
            .fetch_optional(pool)
            .await?;
    if legacy.is_none() {
        return Ok(());
    }
    let rows = sqlx::query(
        "SELECT `player`, `xp`, `coins`, `questPref`, `showProgress`, `activeDeckId`, `createdAt` FROM `career_profile`",
    )
    .fetch_all(pool)
    .await
    .unwrap_or_default();
    let now = now_ms();
    for row in rows {
        let Ok(player) = row.try_get::<String, _>(0) else { continue };
        let key = user_key(&player);
        let xp = row.try_get::<Option<i64>, _>(1).ok().flatten().unwrap_or(0);
        let coins = row.try_get::<Option<i64>, _>(2).ok().flatten().unwrap_or(0);
        let quest_pref = row
            .try_get::<Option<String>, _>(3)
            .ok()
            .flatten()
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "any".into());
        let show_progress = row.try_get::<Option<i64>, _>(4).ok().flatten().unwrap_or(1);
        let active_deck_id = row.try_get::<Option<String>, _>(5).ok().flatten();
        let created = row.try_get::<Option<i64>, _>(6).ok().flatten().unwrap_or(now);
        sqlx::query(
            "INSERT OR IGNORE INTO `profile` (`user`, `created`, `starter`, `coins`, `xp`, `show_progress`, `quest_pref`) \
             VALUES (?, ?, '', ?, ?, ?, ?)",
        )
        .bind(&key)
        .bind(created)
        .bind(coins)
        .bind(xp)
        .bind(show_progress)
        .bind(&quest_pref)
        .execute(pool)
        .await?;
        if let Some(deck_id) = active_deck_id.filter(|s| !s.trim().is_empty()) {
            let _ = sqlx::query("UPDATE `career_decks` SET `active` = 1 WHERE `id` = ? AND `user` = ?")
                .bind(deck_id)
                .bind(&key)
                .execute(pool)
                .await;
        }
    }
    sqlx::query("DROP TABLE IF EXISTS `career_profile`").execute(pool).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::ServerConfig;

    fn req(method: &str, params: Vec<Value>) -> Request {
        Request { id: Some(json!(1)), method: method.into(), params }
    }

    #[tokio::test]
    async fn career_decks_gauntlet_and_limited_draft() {
        let sessions = SessionManager::in_memory(ServerConfig::default()).await.unwrap();
        let cm = CareerModesManager::in_memory(sessions).await.unwrap();
        let alice = Caller { user: Some("Alice".into()), account: true, connection: 1, ..Caller::default() };

        // Named deck save & select
        let Outcome::Result(d) = cm
            .call(
                &alice,
                &req(
                    "careerSaveNamedDeck",
                    vec![json!(""), json!("Red Deck"), json!({"cards": []}), json!(true), json!("standard")],
                ),
                None,
            )
            .await
        else {
            panic!("expected deck");
        };
        let did = d["id"].as_str().unwrap().to_string();
        assert!(matches!(cm.call(&alice, &req("careerSelectDeck", vec![json!(did)]), None).await, Outcome::Result(_)));

        // Gauntlet start -> pick -> move -> abandon (persisted in SQLite `runs`)
        sqlx::query("INSERT OR REPLACE INTO profile (user, created, starter, coins) VALUES ('alice', 1, '', 200)")
            .execute(cm.pool())
            .await
            .unwrap();
        let Outcome::Result(started) = cm.call(&alice, &req("careerGauntletStart", vec![json!({})]), None).await else {
            panic!("expected gauntlet start");
        };
        assert_eq!(started["state"], json!("active"));
        let opts: Vec<Value> =
            started["offer"]["options"].as_array().unwrap().iter().take(2).map(|o| o["id"].clone()).collect();
        let Outcome::Result(picked) = cm.call(&alice, &req("careerGauntletPick", vec![json!(opts)]), None).await else {
            panic!("expected gauntlet pick");
        };
        let first_node = picked["choices"][0].as_str().unwrap().to_string();
        let Outcome::Result(moved) = cm.call(&alice, &req("careerGauntletMove", vec![json!(first_node)]), None).await
        else {
            panic!("expected moved");
        };
        assert_eq!(moved["at"], json!(first_node));
        assert!(matches!(cm.call(&alice, &req("careerGauntletAbandon", vec![]), None).await, Outcome::Result(_)));

        // Career Limited start rejects without coins / catalog instead of minting fake Sample Cards
        assert!(matches!(
            cm.call(&alice, &req("careerLimitedStart", vec![json!("draft"), json!("FDN")]), None).await,
            Outcome::Error { .. }
        ));
        sqlx::query("UPDATE profile SET coins = 500 WHERE user = 'alice'").execute(&cm.pool).await.unwrap();
        assert!(matches!(
            cm.call(&alice, &req("careerLimitedStart", vec![json!("draft"), json!("FDN")]), None).await,
            Outcome::Error { .. }
        ));

        // Seed a persisted draft run in SQLite `runs` to verify state -> coach -> pick -> abandon
        let sample_pack: Vec<LimitedCard> = (0..15)
            .map(|i| LimitedCard {
                id: format!("fdn-{i}"),
                name: format!("Bolt {i}"),
                set_code: "FDN".into(),
                card_number: format!("{}", i + 1),
                rarity: if i == 0 {
                    "RARE"
                } else if i < 4 {
                    "UNCOMMON"
                } else {
                    "COMMON"
                }
                .into(),
                mana_value: i % 5 + 1,
                colors: 8,
                is_land: false,
                is_creature: i % 2 == 0,
            })
            .collect();
        let seeded = LimitedRunData {
            kind: "draft".into(),
            shape: "classic".into(),
            set_code: "FDN".into(),
            set_name: "Foundations".into(),
            phase: "draft".into(),
            round: 1,
            pick: 1,
            current_pack: sample_pack,
            unopened: Vec::new(),
            pool: Vec::new(),
            added: Vec::new(),
            deck: json!([]),
            cards_kept: false,
            cube: false,
        };
        sqlx::query(
            "INSERT INTO runs (id, user, kind, started, ended, state, wins, losses, data) \
             VALUES ('lim-test-1', 'alice', 'draft', 1000, NULL, 'active', 0, 0, ?)",
        )
        .bind(serde_json::to_string(&seeded).unwrap())
        .execute(&cm.pool)
        .await
        .unwrap();
        let Outcome::Result(lim_state) = cm.call(&alice, &req("careerLimited", vec![]), None).await else {
            panic!("expected limited state");
        };
        assert_eq!(lim_state["draftEntry"], LIMITED_DRAFT_ENTRY);
        assert_eq!(lim_state["sealedEntry"], LIMITED_SEALED_ENTRY);
        assert_eq!(lim_state["run"]["pack"].as_array().unwrap().len(), 15);
        let Outcome::Result(coach) = cm.call(&alice, &req("careerLimitedCoach", vec![]), None).await else {
            panic!("expected coach");
        };
        let pick_idx = coach["recommendedIndex"].as_u64().unwrap();
        let Outcome::Result(after) = cm.call(&alice, &req("careerLimitedPick", vec![json!(pick_idx)]), None).await
        else {
            panic!("expected pick");
        };
        assert_eq!(after["pool"].as_array().unwrap().len(), 1);
        assert!(matches!(cm.call(&alice, &req("careerLimitedAbandon", vec![]), None).await, Outcome::Result(_)));
        let kept: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM cards WHERE user = 'alice' AND set_code = 'FDN'")
            .fetch_one(&cm.pool)
            .await
            .unwrap();
        assert_eq!(kept, 1);
        assert_eq!(after["pool"].as_array().unwrap().len(), 1);
    }

    #[tokio::test]
    async fn unified_profile_schema_shares_balances_across_career_payouts_session_and_modes() {
        use crate::admin::AdminStores;
        use crate::payouts::{CareerTable, Event};
        use crate::session::{ServerConfig, SessionManager};
        use sqlx::sqlite::SqliteConnectOptions;
        use sqlx::ConnectOptions;

        let dir = std::env::temp_dir().join(format!("playmat-unified-career-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let career_path = dir.join("career.db");
        let solo_path = dir.join("solo.db");
        let admin_path = dir.join("web_admin.db");
        let content_dir = dir.join("content");
        std::fs::create_dir_all(&content_dir).unwrap();
        std::fs::write(
            content_dir.join("rewards.json"),
            r#"{"renownXp": 5000, "turnFloor": 3, "capsules": {"levelTokens": 1, "levelTokensEvery": 5}}"#,
        )
        .unwrap();
        std::fs::write(content_dir.join("levels.json"), r#"[{"level": 2, "coins": 25, "packs": 0}]"#).unwrap();
        let views_path = dir.join("career-views.json");
        std::fs::write(
            &views_path,
            r#"{"quests": [], "achievements": [], "opponents": [], "cosmetics": [], "starters": [{"id": "red", "name": "Red"}], "starterCards": {"red": [{"name": "Mountain", "setCode": "FDN", "cardNumber": "280", "rarity": "LAND", "amount": 20}]}}"#,
        )
        .unwrap();

        // Create legacy career_profile table + Java career auxiliary tables to also exercise migration
        {
            let mut db =
                SqliteConnectOptions::new().filename(&career_path).create_if_missing(true).connect().await.unwrap();
            for sql in [
                "CREATE TABLE career_profile (player VARCHAR COLLATE NOCASE PRIMARY KEY, xp INTEGER DEFAULT 0, \
                 level INTEGER DEFAULT 1, coins INTEGER DEFAULT 100, renown INTEGER DEFAULT 0, \
                 questPref VARCHAR DEFAULT 'any', showProgress INTEGER DEFAULT 1, activeDeckId VARCHAR, createdAt BIGINT)",
                "INSERT INTO career_profile (player, xp, level, coins, renown, questPref, showProgress, createdAt) \
                 VALUES ('Alice', 260, 2, 150, 0, 'commander', 1, 1000)",
                "CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL)",
                "CREATE TABLE cards (user TEXT NOT NULL, set_code TEXT NOT NULL, card_number TEXT NOT NULL, \
                 name TEXT NOT NULL, rarity TEXT NOT NULL, count INTEGER NOT NULL, PRIMARY KEY (user, set_code, card_number))",
                "CREATE TABLE stats (user TEXT NOT NULL, counter TEXT NOT NULL, value INTEGER NOT NULL, PRIMARY KEY (user, counter))",
                "CREATE TABLE quests (user TEXT NOT NULL, slot INTEGER NOT NULL, quest TEXT NOT NULL, \
                 progress INTEGER NOT NULL DEFAULT 0, assigned TEXT NOT NULL, PRIMARY KEY (user, slot))",
                "CREATE TABLE achievements (user TEXT NOT NULL, id TEXT NOT NULL, at INTEGER NOT NULL, PRIMARY KEY (user, id))",
                "CREATE TABLE unlocks (user TEXT NOT NULL, kind TEXT NOT NULL, item TEXT NOT NULL, at INTEGER NOT NULL, PRIMARY KEY (user, kind, item))",
                "CREATE TABLE weekly (user TEXT NOT NULL, week TEXT NOT NULL, wins INTEGER NOT NULL DEFAULT 0, PRIMARY KEY (user, week))",
                "CREATE TABLE daily (user TEXT NOT NULL, day TEXT NOT NULL, wins INTEGER NOT NULL DEFAULT 0, \
                 games INTEGER NOT NULL DEFAULT 0, person_games INTEGER NOT NULL DEFAULT 0, PRIMARY KEY (user, day))",
                "CREATE TABLE payouts (match_key TEXT PRIMARY KEY, user TEXT NOT NULL, at INTEGER NOT NULL, \
                 opponent TEXT NOT NULL, won INTEGER NOT NULL, coins INTEGER NOT NULL, xp INTEGER NOT NULL, note TEXT)",
                "CREATE TABLE pair_games (day TEXT NOT NULL, pair TEXT NOT NULL, games INTEGER NOT NULL DEFAULT 0, PRIMARY KEY (day, pair))",
                "CREATE TABLE token_log (user TEXT NOT NULL, at INTEGER NOT NULL, amount INTEGER NOT NULL, reason TEXT NOT NULL)",
            ] {
                sqlx::query(sql).execute(&mut db).await.unwrap();
            }
            let mut solo_db =
                SqliteConnectOptions::new().filename(&solo_path).create_if_missing(true).connect().await.unwrap();
            sqlx::query(
                "CREATE TABLE IF NOT EXISTS user_state (user TEXT NOT NULL, key TEXT NOT NULL, value TEXT NOT NULL, updated INTEGER NOT NULL, PRIMARY KEY (user, key))",
            )
            .execute(&mut solo_db)
            .await
            .unwrap();
            let mut adm =
                SqliteConnectOptions::new().filename(&admin_path).create_if_missing(true).connect().await.unwrap();
            sqlx::query(
                "CREATE TABLE IF NOT EXISTS `admin_setting` (`name` VARCHAR, `value` VARCHAR, `changedBy` VARCHAR, `changedAt` BIGINT, PRIMARY KEY (`name`))",
            )
            .execute(&mut adm)
            .await
            .unwrap();
        }

        let sessions = SessionManager::open_dir(&dir, ServerConfig { owner: "Boss".into(), ..ServerConfig::default() })
            .await
            .unwrap();
        let cm = CareerModesManager::open(Some(&career_path), sessions.clone()).await.unwrap();
        sessions.set_career(cm.pool().clone());

        let mut stores = AdminStores::open(&admin_path, None, "Boss").await.unwrap();
        stores.add_career(&career_path, Some(&content_dir)).await.unwrap();
        stores.add_career_views(&views_path);

        let alice = Caller { user: Some("Alice".into()), account: true, connection: 1, ..Caller::default() };
        let boss = Caller { user: Some("Boss".into()), admin: true, connection: 2, ..Caller::default() };

        // Migrated career_profile row is visible in career.rs, career_modes.rs, and session.rs
        let Outcome::Result(cm_state) = cm.call(&alice, &req("careerState", vec![]), None).await else {
            panic!("expected careerState");
        };
        assert_eq!(cm_state["profile"]["coins"], 150);
        assert_eq!(cm_state["profile"]["xp"], 260);
        assert_eq!(cm_state["profile"]["level"], 2);
        assert_eq!(cm_state["profile"]["questPref"], "commander");

        let Outcome::Result(c_prof) = stores.call(&alice, &req("careerShowProgress", vec![json!(true)]), true).await
        else {
            panic!("expected careerShowProgress");
        };
        assert_eq!(c_prof["coins"], 150);
        assert_eq!(c_prof["xp"], 260);
        assert_eq!(c_prof["level"], 2);

        // Payout via payouts.rs updates profile & progress_games
        let ev = Event {
            event: "matchEnded".into(),
            key: "match-unified-1".into(),
            at: 1_700_000_000_000,
            day: "2026-12-07".into(),
            xp_percent: 100,
            coin_percent: 100,
            career: Some(CareerTable {
                user: "Alice".into(),
                kind: "duel".into(),
                opponent: Some("opp-1".into()),
                tier: 1,
                assisted: None,
            }),
            finished: None,
            won: true,
            turns: 5,
            counters: Default::default(),
            moments: Vec::new(),
        };
        assert_eq!(stores.record_and_pay_standalone_event(&ev).await, Some(true));

        // Both career_modes.rs and session.rs see the exact updated balances (+25 coins, +100 xp from duel win)
        let Outcome::Result(cm_after_pay) = cm.call(&alice, &req("careerState", vec![]), None).await else {
            panic!("expected careerState");
        };
        let Outcome::Result(c_after_pay) =
            stores.call(&alice, &req("careerShowProgress", vec![json!(true)]), true).await
        else {
            panic!("expected careerShowProgress");
        };
        let Outcome::Result(adm_after_pay) = sessions.call(&boss, &req("adminCareer", vec![json!("Alice")])).await
        else {
            panic!("expected adminCareer");
        };
        assert_eq!(cm_after_pay["profile"]["coins"], c_after_pay["coins"]);
        assert_eq!(cm_after_pay["profile"]["xp"], c_after_pay["xp"]);
        assert_eq!(adm_after_pay["coins"], c_after_pay["coins"]);
        assert_eq!(adm_after_pay["xp"], c_after_pay["xp"]);
        assert_eq!(adm_after_pay["games"].as_array().unwrap().len(), 1);

        // Spending coins in career_modes.rs (careerBuyPack) is reflected in career.rs and session.rs
        let coins_before_buy = c_after_pay["coins"].as_i64().unwrap();
        let Outcome::Result(pack) = cm.call(&alice, &req("careerBuyPack", vec![json!("FDN")]), None).await else {
            panic!("expected careerBuyPack");
        };
        assert_eq!(pack["coins"], coins_before_buy - 100);
        let Outcome::Result(c_after_buy) =
            stores.call(&alice, &req("careerShowProgress", vec![json!(true)]), true).await
        else {
            panic!("expected careerShowProgress");
        };
        let Outcome::Result(adm_after_buy) = sessions.call(&boss, &req("adminCareer", vec![json!("Alice")])).await
        else {
            panic!("expected adminCareer");
        };
        assert_eq!(c_after_buy["coins"], coins_before_buy - 100);
        assert_eq!(adm_after_buy["coins"], coins_before_buy - 100);

        // Revoking payout via session.rs updates profile seen by career.rs & career_modes.rs
        let Outcome::Result(revoked) = sessions
            .call(
                &boss,
                &req("adminCareerRevoke", vec![json!("Alice"), json!("match-unified-1"), json!("test revoke")]),
            )
            .await
        else {
            panic!("expected adminCareerRevoke");
        };
        assert_eq!(revoked, json!(true));
        let Outcome::Result(cm_after_revoke) = cm.call(&alice, &req("careerState", vec![]), None).await else {
            panic!("expected careerState");
        };
        let Outcome::Result(c_after_revoke) =
            stores.call(&alice, &req("careerShowProgress", vec![json!(true)]), true).await
        else {
            panic!("expected careerShowProgress");
        };
        assert_eq!(cm_after_revoke["profile"]["coins"], c_after_revoke["coins"]);
        assert_eq!(cm_after_revoke["profile"]["xp"], c_after_revoke["xp"]);
        assert_eq!(c_after_revoke["xp"], 260);

        // Duplicate call for the same event key must return Some(false) even with another pending event queued.
        let mut ev_other = ev.clone();
        ev_other.key = "match-unified-other-pending".into();
        let other_json = serde_json::to_string(&ev_other).unwrap();
        sqlx::query("INSERT INTO payout_events (key, at, event, state) VALUES (?, ?, ?, 'pending')")
            .bind(&ev_other.key)
            .bind(ev_other.at + 1)
            .bind(other_json)
            .execute(cm.pool())
            .await
            .unwrap();
        assert_eq!(stores.record_and_pay_standalone_event(&ev).await, Some(false));

        // Concurrent payouts_pass + record_and_pay_standalone_event must still report Some(true) for the inserter.
        let mut ev_race = ev.clone();
        ev_race.key = "match-unified-race".into();
        ev_race.at = ev.at + 2;
        let (_pass, paid_race) = tokio::join!(
            stores.payouts_pass(crate::payouts::PayoutRoute::Rust, None),
            stores.record_and_pay_standalone_event(&ev_race),
        );
        assert_eq!(paid_race, Some(true));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn all_13_career_mode_play_rpcs_create_real_lobby_tables_and_emit_host_game() {
        use crate::event::EventManager;
        use crate::session::PushEvent;

        let sessions = SessionManager::in_memory(ServerConfig::default()).await.unwrap();
        let lobby = LobbyManager::in_memory(sessions.clone(), EventManager::new()).await.unwrap();
        let games = crate::game_api::GameManager::new(std::env::temp_dir(), sessions.clone(), lobby.clone());
        let solo = crate::solo::SoloManager::in_memory(sessions.clone(), lobby.clone(), games).await.unwrap();
        let cm = CareerModesManager::in_memory(sessions.clone()).await.unwrap().with_lobby(lobby.clone());
        cm.set_solo_pool(solo.pool().clone());
        {
            let mut cd = (**cm.content.read().unwrap()).clone();
            cd.puzzles.insert(0, json!({"id": "puz-bolt", "name": "Bolt Lethal", "text": "Win this turn."}));
            *cm.content.write().unwrap() = Arc::new(cd);
        }
        sqlx::query(
            "INSERT INTO mined_puzzles (id, created, user, depth, source, puzzle) VALUES ('mined-42', 1, 'alice', 2, 'sim', ?)",
        )
        .bind(json!({"name": "Mined 42", "text": "Win."}).to_string())
        .execute(solo.pool())
        .await
        .unwrap();

        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        sessions.register_connection(1, "127.0.0.1", tx);
        let alice = Caller {
            user: Some("Alice".into()),
            account: true,
            ip: "127.0.0.1".into(),
            connection: 1,
            ..Caller::default()
        };
        sessions.call(&alice, &req("connectUser", vec![json!("Alice"), json!(""), json!("s1")])).await;

        // Start active Gauntlet and Limited runs so their play RPCs launch real matches
        cm.ensure_profile("Alice").await;
        sqlx::query("UPDATE profile SET coins = 200 WHERE user = 'alice'").execute(cm.pool()).await.unwrap();
        let Outcome::Result(g_started) = cm.call(&alice, &req("careerGauntletStart", vec![json!({})]), None).await
        else {
            panic!("expected careerGauntletStart");
        };
        let g_picks: Vec<Value> =
            g_started["offer"]["options"].as_array().unwrap().iter().take(2).map(|o| o["id"].clone()).collect();
        let Outcome::Result(g_picked) = cm.call(&alice, &req("careerGauntletPick", vec![json!(g_picks)]), None).await
        else {
            panic!("expected careerGauntletPick");
        };
        let g_first = g_picked["choices"][0].as_str().unwrap().to_string();
        assert!(matches!(
            cm.call(&alice, &req("careerGauntletMove", vec![json!(g_first)]), None).await,
            Outcome::Result(_)
        ));
        // Seed an active sealed run in SQLite `runs` so careerLimitedPlay launches a real table
        let seeded_pool: Vec<LimitedCard> = (0..23)
            .map(|i| LimitedCard {
                id: format!("bolt-{i}"),
                name: "Lightning Bolt".into(),
                set_code: "FDN".into(),
                card_number: format!("{}", i + 1),
                rarity: "COMMON".into(),
                mana_value: 1,
                colors: 8,
                is_land: false,
                is_creature: false,
            })
            .collect();
        let seeded_sealed = LimitedRunData {
            kind: "sealed".into(),
            shape: "classic".into(),
            set_code: "FDN".into(),
            set_name: "Foundations".into(),
            phase: "play".into(),
            round: 6,
            pick: 0,
            current_pack: Vec::new(),
            unopened: Vec::new(),
            pool: seeded_pool,
            added: Vec::new(),
            deck: json!([{"cardName": "Mountain", "amount": 17}, {"cardName": "Lightning Bolt", "amount": 23}]),
            cards_kept: true,
            cube: false,
        };
        sqlx::query(
            "INSERT INTO runs (id, user, kind, started, ended, state, wins, losses, data) \
             VALUES ('lim-sealed-1', 'alice', 'sealed', 1000, NULL, 'active', 0, 0, ?)",
        )
        .bind(serde_json::to_string(&seeded_sealed).unwrap())
        .execute(&cm.pool)
        .await
        .unwrap();

        let custom_puzzle = json!({
            "id": "custom-1",
            "name": "Custom Lethal",
            "text": "Win this turn.",
            "objective": "win",
            "playerLife": 20,
            "opponentLife": 3,
            "playerHand": ["Lightning Bolt"],
            "playerBattlefield": [{"name": "Mountain", "tapped": false}],
            "opponentHand": [],
            "opponentBattlefield": [],
        });

        let cases: Vec<(&str, Vec<Value>)> = vec![
            ("careerPlay", vec![json!("wren")]),
            ("careerCommanderPlay", vec![json!("cmd-1")]),
            ("careerCampaignPlay", vec![json!("ravnica"), json!("n1")]),
            ("careerPuzzlePlay", vec![json!("puz-bolt")]),
            ("careerDailyPuzzlePlay", vec![]),
            ("careerPuzzleFilePlay", vec![custom_puzzle]),
            ("careerMinedPuzzlePlay", vec![json!("mined-42")]),
            ("careerHordePlay", vec![json!("zombie-horde")]),
            ("careerArchenemyPlay", vec![json!("nicol-bolas")]),
            ("careerThgPlay", vec![json!("thg-1"), json!("partner-1")]),
            ("careerChallengePlay", vec![]),
            ("careerGauntletPlay", vec![]),
            ("careerLimitedPlay", vec![]),
        ];

        for (method, params) in cases {
            let Outcome::Result(res) = cm.call(&alice, &req(method, params), None).await else {
                panic!("expected Outcome::Result for {method}");
            };
            let table_id = res["tableId"].as_str().unwrap_or_else(|| panic!("{method} missing tableId"));
            let game_id = res["gameId"].as_str().unwrap_or_else(|| panic!("{method} missing gameId"));

            let table = lobby
                .table_for_game(game_id)
                .unwrap_or_else(|| panic!("{method} did not create a real LobbyManager table"));
            assert_eq!(table.table_id, table_id, "{method} tableId mismatch");
            assert_eq!(table.state, "DUELING", "{method} table should be DUELING");

            let PushEvent::Event(host_ev) = rx.try_recv().unwrap_or_else(|_| panic!("{method} missing HOST_GAME"))
            else {
                panic!("{method} expected HOST_GAME event");
            };
            assert_eq!(host_ev["method"], "HOST_GAME", "{method}");
            assert_eq!(host_ev["objectId"], game_id, "{method}");
            assert_eq!(host_ev["data"]["tableId"], table_id, "{method}");
            if method == "careerPuzzleFilePlay" {
                assert!(host_ev["data"].get("career").is_none(), "{method} must omit career metadata");
            } else {
                assert!(host_ev["data"]["career"].is_object(), "{method} missing career metadata");
            }
            let seats = host_ev["data"]["seats"].as_array().unwrap();
            assert!(seats.len() >= 2, "{method} needs at least 2 seats");
            for s in seats {
                assert!(!s["deck"].as_array().unwrap().is_empty(), "{method} seat {} has empty deck", s["name"]);
            }

            match method {
                "careerCommanderPlay" => {
                    assert_eq!(host_ev["data"]["startingLife"], 40);
                    assert!(!seats[1]["commanders"].as_array().unwrap().is_empty());
                }
                "careerPuzzlePlay" | "careerDailyPuzzlePlay" | "careerPuzzleFilePlay" | "careerMinedPuzzlePlay" => {
                    assert!(host_ev["data"]["setup"]["puzzle"].is_object(), "{method} missing puzzle setup");
                }
                "careerHordePlay" => {
                    assert!(host_ev["data"]["setup"]["horde"].is_object(), "{method} missing horde setup");
                }
                "careerArchenemyPlay" => {
                    assert!(host_ev["data"]["setup"]["archenemy"].is_object(), "{method} missing archenemy setup");
                    assert_eq!(seats.len(), 4);
                }
                "careerThgPlay" => {
                    assert!(host_ev["data"]["setup"]["thg"].is_object(), "{method} missing thg setup");
                    assert_eq!(host_ev["data"]["allyTeams"], json!([0, 0, 1, 1]));
                    assert_eq!(host_ev["data"]["startingLife"], 30);
                    assert_eq!(seats.len(), 4);
                }
                _ => {}
            }

            let PushEvent::Event(start_ev) = rx.try_recv().unwrap_or_else(|_| panic!("{method} missing START_GAME"))
            else {
                panic!("{method} expected START_GAME event");
            };
            assert_eq!(start_ev["method"], "START_GAME", "{method}");
            assert_eq!(start_ev["objectId"], game_id, "{method}");
            assert_eq!(start_ev["data"]["currentTableId"], table_id, "{method}");
        }
    }

    #[tokio::test]
    async fn real_career_loaders_and_content_pack_reload_work_without_career_views_json() {
        use crate::event::EventManager;
        use crate::game_api::GameManager;
        use crate::solo::SoloManager;

        let dir = std::env::temp_dir().join(format!("playmat-career-reload-{}", uuid::Uuid::new_v4()));
        let packs_dir = dir.join("packs");
        std::fs::create_dir_all(&packs_dir).unwrap();

        let sessions =
            SessionManager::in_memory(ServerConfig { owner: "Boss".into(), ..ServerConfig::default() }).await.unwrap();
        let lobby = LobbyManager::in_memory(sessions.clone(), EventManager::new()).await.unwrap();
        let games = GameManager::new(dir.clone(), sessions.clone(), lobby.clone());
        let solo =
            SoloManager::open(None, packs_dir.clone(), sessions.clone(), lobby.clone(), games, false).await.unwrap();
        let cm = CareerModesManager::in_memory(sessions.clone()).await.unwrap().with_lobby(lobby.clone());
        cm.set_packs_dir(packs_dir.clone());
        let cm_for_hook = cm.clone();
        solo.add_content_reload_hook(Arc::new(move || cm_for_hook.reload_content()));

        let alice = Caller { user: Some("Alice".into()), account: true, connection: 1, ..Caller::default() };
        let boss = Caller { user: Some("Boss".into()), admin: true, connection: 2, ..Caller::default() };

        // Listings serve real loaded Career JSON data (not hardcoded 1-item stubs)
        let Outcome::Result(puzzles) = cm.call(&alice, &req("careerPuzzles", vec![]), None).await else {
            panic!("expected careerPuzzles");
        };
        assert!(puzzles.as_array().unwrap().len() >= 30);

        let Outcome::Result(campaigns) = cm.call(&alice, &req("careerCampaigns", vec![]), None).await else {
            panic!("expected careerCampaigns");
        };
        assert!(campaigns.as_array().unwrap().iter().any(|c| c["id"] == "five-paths"));

        let Outcome::Result(hordes) = cm.call(&alice, &req("careerHordes", vec![]), None).await else {
            panic!("expected careerHordes");
        };
        assert!(hordes.as_array().unwrap().iter().any(|h| h["id"] == "shamblers"));

        let Outcome::Result(arch) = cm.call(&alice, &req("careerArchenemy", vec![]), None).await else {
            panic!("expected careerArchenemy");
        };
        assert!(arch["encounters"].as_array().unwrap().iter().any(|e| e["id"] == "hunt-tyrant"));

        let Outcome::Result(thg) = cm.call(&alice, &req("careerThg", vec![]), None).await else {
            panic!("expected careerThg");
        };
        assert!(thg["pairs"].as_array().unwrap().iter().any(|p| p["id"] == "guild-clash"));

        // In-memory CareerViews works without career-views.json
        let views = crate::career::CareerViews::from_content_dir(
            crate::career_content::resolve_career_dir(),
            Some(packs_dir.clone()),
        );
        assert!(views.view("starters").and_then(|v| v.as_array().map(Vec::len)).unwrap_or(0) >= 10);
        assert!(views.view("opponents").and_then(|v| v.as_array().map(Vec::len)).unwrap_or(0) >= 5);
        assert!(views.view("machines").and_then(|v| v.as_array().map(Vec::len)).unwrap_or(0) >= 3);

        // adminContentPackReload refreshes cleanly
        let Outcome::Result(reloaded) = solo.call(&boss, &req("adminContentPackReload", vec![])).await else {
            panic!("expected adminContentPackReload");
        };
        assert!(reloaded.is_array());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn career_opponents_views_include_win_coins_and_order() {
        let dir = crate::career_content::resolve_career_dir().expect("career dir");
        let data = CareerData::load(Some(&dir), None);
        let views = data.build_views();
        let opps = views["opponents"].as_array().expect("opponents array");
        assert!(!opps.is_empty());
        for entry in opps {
            let v = &entry["view"];
            let tier = v["tier"].as_i64().unwrap();
            let expected = match tier {
                1 => 25,
                2 => 30,
                3 => 35,
                4 => 45,
                _ => 60,
            };
            assert_eq!(v["winCoins"], json!(expected), "opponent {}", v["id"]);
            assert!(v["pips"].as_i64().unwrap() >= 1);
            assert!(v["pips"].as_i64().unwrap() <= 5);
            assert_eq!(entry["nemesis"]["bounty"], json!(40));
        }
        // Within tier 1 non-rival non-raid, easiest (highest measured) comes first
        let t1_ids: Vec<&str> = opps
            .iter()
            .filter(|e| e["view"]["tier"] == 1 && e["view"]["rivalChapter"].is_null() && e["view"]["raid"].is_null())
            .filter_map(|e| e["view"]["id"].as_str())
            .collect();
        assert!(t1_ids.len() >= 2);
        let m0 = data.find_opponent(t1_ids[0]).unwrap()["measured"].as_i64().unwrap_or(50);
        let m1 = data.find_opponent(t1_ids[1]).unwrap()["measured"].as_i64().unwrap_or(50);
        assert!(m0 >= m1, "expected easiest first: {m0} >= {m1}");
    }

    #[tokio::test]
    async fn career_weekly_and_daily_read_real_db_tables() {
        let sessions = SessionManager::in_memory(ServerConfig::default()).await.unwrap();
        let cm = CareerModesManager::in_memory(sessions).await.unwrap();
        let alice = Caller { user: Some("Alice".into()), account: true, connection: 1, ..Caller::default() };
        let (day, week) = crate::career::utc_day_and_week(now_ms());

        sqlx::query("INSERT INTO weekly (user, week, wins) VALUES ('alice', ?, 7)")
            .bind(&week)
            .execute(cm.pool())
            .await
            .unwrap();
        sqlx::query("INSERT INTO daily (user, day, wins, games, person_games) VALUES ('alice', ?, 3, 5, 1)")
            .bind(&day)
            .execute(cm.pool())
            .await
            .unwrap();

        let Outcome::Result(w) = cm.call(&alice, &req("careerWeekly", vec![]), None).await else {
            panic!("expected careerWeekly");
        };
        assert_eq!(w["week"], json!(week));
        assert_eq!(w["wins"], json!(7));
        assert_eq!(w["goals"], json!([5, 10, 15]));
        assert_eq!(w["nextGoal"], json!(10));

        let Outcome::Result(d) = cm.call(&alice, &req("careerDaily", vec![]), None).await else {
            panic!("expected careerDaily");
        };
        assert_eq!(d["day"], json!(day));
        assert_eq!(d["wins"], json!(3));
        assert_eq!(d["games"], json!(5));
        assert_eq!(d["nextWin"], json!(4));
        assert_eq!(d["firstWinPaid"], json!(true));
        assert_eq!(d["firstPersonGamePaid"], json!(true));
        assert_eq!(d["winCoins"], json!([30, 25, 25, 20, 20, 15, 15, 10, 10, 10]));
    }

    #[tokio::test]
    async fn career_campaigns_compute_school_open_and_node_states() {
        let sessions = SessionManager::in_memory(ServerConfig::default()).await.unwrap();
        let cm = CareerModesManager::in_memory(sessions).await.unwrap();
        let alice = Caller { user: Some("Alice".into()), account: true, connection: 1, ..Caller::default() };

        // Seed 3 chapter bosses of five-paths (which unlocks Pioneer school via five-paths@3)
        let data = cm.content();
        let fp = data.find_campaign("five-paths").expect("five-paths campaign");
        let mut seeded = 0;
        for ch in fp["chapters"].as_array().unwrap().iter().take(3) {
            let boss_id = campaign_boss_of(ch).unwrap()["id"].as_str().unwrap();
            sqlx::query("INSERT INTO campaign_nodes (user, campaign, node, done_at, choice) VALUES ('alice', 'five-paths', ?, 1, '')")
                .bind(boss_id)
                .execute(cm.pool())
                .await
                .unwrap();
            seeded += 1;
        }
        assert_eq!(seeded, 3);

        let Outcome::Result(camps) = cm.call(&alice, &req("careerCampaigns", vec![]), None).await else {
            panic!("expected careerCampaigns");
        };
        let list = camps.as_array().unwrap();
        let pioneer = list.iter().find(|c| c["id"] == "pioneer").expect("pioneer school");
        assert_eq!(pioneer["open"], json!(true));
        assert_eq!(pioneer["missing"], json!([]));
        let fp_view = list.iter().find(|c| c["id"] == "five-paths").expect("five-paths");
        assert_eq!(fp_view["bosses"], json!(3));
        assert_eq!(fp_view["done"], json!(3));
        // Vintage should still be locked
        let vintage = list.iter().find(|c| c["id"] == "vintage").expect("vintage school");
        assert_eq!(vintage["open"], json!(false));
        assert!(!vintage["missing"].as_array().unwrap().is_empty());
        // Check a pioneer first node is open
        let first_state = pioneer["chapters"][0]["nodes"][0]["state"].as_str().unwrap();
        assert_eq!(first_state, "open");
    }

    #[tokio::test]
    async fn career_gauntlet_state_start_pick_move_abandon_persists_in_runs() {
        let sessions = SessionManager::in_memory(ServerConfig::default()).await.unwrap();
        let cm = CareerModesManager::in_memory(sessions).await.unwrap();
        let alice = Caller { user: Some("Alice".into()), account: true, connection: 1, ..Caller::default() };

        let Outcome::Result(st0) = cm.call(&alice, &req("careerGauntlet", vec![]), None).await else {
            panic!("expected careerGauntlet");
        };
        assert_eq!(st0["entryCoins"], json!(50));
        assert_eq!(st0["maxWins"], json!(8));
        assert!(st0["modes"].as_array().unwrap().len() >= 3);
        assert!(st0["variants"].as_array().unwrap().len() >= 5);
        assert!(st0["run"].is_null());

        sqlx::query("UPDATE profile SET coins = 120 WHERE user = 'alice'").execute(cm.pool()).await.unwrap();
        let Outcome::Result(run) = cm
            .call(&alice, &req("careerGauntletStart", vec![json!({"mode": "map", "variant": "jumpstart"})]), None)
            .await
        else {
            panic!("expected careerGauntletStart");
        };
        assert_eq!(run["state"], json!("active"));
        assert_eq!(run["offer"]["kind"], json!("start"));
        assert_eq!(run["offer"]["pick"], json!(2));
        assert!(run["map"].as_array().unwrap().len() >= 4);
        let coins_after: i64 =
            sqlx::query_scalar("SELECT coins FROM profile WHERE user = 'alice'").fetch_one(cm.pool()).await.unwrap();
        assert_eq!(coins_after, 70);

        let pack_ids: Vec<Value> =
            run["offer"]["options"].as_array().unwrap().iter().take(2).map(|o| o["id"].clone()).collect();
        let Outcome::Result(picked) = cm.call(&alice, &req("careerGauntletPick", vec![json!(pack_ids)]), None).await
        else {
            panic!("expected careerGauntletPick");
        };
        assert_eq!(picked["deckSize"], json!(40));
        let first_node = picked["choices"][0].as_str().unwrap().to_string();
        let Outcome::Result(moved) = cm.call(&alice, &req("careerGauntletMove", vec![json!(first_node)]), None).await
        else {
            panic!("expected careerGauntletMove");
        };
        assert_eq!(moved["at"], json!(first_node));
        assert!(moved["next"].is_object());

        let Outcome::Result(ab) = cm.call(&alice, &req("careerGauntletAbandon", vec![]), None).await else {
            panic!("expected careerGauntletAbandon");
        };
        assert_eq!(ab["state"], json!("abandoned"));

        let Outcome::Result(st1) = cm.call(&alice, &req("careerGauntlet", vec![]), None).await else {
            panic!("expected careerGauntlet after abandon");
        };
        assert!(st1["run"].is_null());
        assert_eq!(st1["recent"].as_array().unwrap().len(), 1);
        assert_eq!(st1["recent"][0]["state"], json!("abandoned"));
    }

    #[tokio::test]
    async fn career_shop_filters_boosters_excludes_guru_and_buy_pack_adds_cards_and_uses_tokens() {
        let dir = std::env::temp_dir().join(format!("playmat-shop-cat-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let cat_path = dir.join("catalog.sqlite");
        {
            use sqlx::sqlite::SqliteConnectOptions;
            use sqlx::ConnectOptions;
            let mut db =
                SqliteConnectOptions::new().filename(&cat_path).create_if_missing(true).connect().await.unwrap();
            for sql in [
                "CREATE TABLE meta (key TEXT PRIMARY KEY, value BLOB NOT NULL)",
                "INSERT INTO meta (key, value) VALUES ('stamp', X'353A31')",
                "CREATE TABLE printings (id INTEGER PRIMARY KEY, set_code TEXT NOT NULL, card_number TEXT NOT NULL, name TEXT NOT NULL, view BLOB NOT NULL, rarity TEXT NOT NULL, extra_deck INTEGER NOT NULL, mass_land_destruction INTEGER NOT NULL, extra_turn INTEGER NOT NULL, identity INTEGER NOT NULL, commander_flags INTEGER NOT NULL)",
                "CREATE TABLE sets (code TEXT PRIMARY KEY, standard_legal INTEGER NOT NULL, release_date INTEGER NOT NULL)",
                "CREATE TABLE results (method TEXT PRIMARY KEY, json TEXT NOT NULL)",
                "CREATE TABLE cards (ord INTEGER PRIMARY KEY, printing INTEGER NOT NULL, name_rank INTEGER NOT NULL, name TEXT NOT NULL, set_code TEXT NOT NULL, card_number TEXT NOT NULL, card_number_int INTEGER NOT NULL, rarity TEXT NOT NULL, types TEXT, subtypes TEXT, supertypes TEXT, mana_value INTEGER NOT NULL, colors INTEGER NOT NULL, identity INTEGER NOT NULL, various_art INTEGER NOT NULL, double_faced INTEGER NOT NULL, modal_double_faced INTEGER NOT NULL, search_names TEXT NOT NULL, search_rules TEXT NOT NULL, search_types TEXT NOT NULL)",
                "CREATE TABLE enums (kind TEXT NOT NULL, position INTEGER NOT NULL, name TEXT NOT NULL, text TEXT NOT NULL, include_in_search INTEGER NOT NULL, PRIMARY KEY (kind, position))",
                "CREATE TABLE format_sets (format TEXT NOT NULL, position INTEGER NOT NULL, set_code TEXT NOT NULL, PRIMARY KEY (format, position))",
                "CREATE TABLE formats (name TEXT PRIMARY KEY, plain INTEGER NOT NULL, title TEXT, short_name TEXT, deck_min INTEGER, sideboard_min INTEGER)",
                "CREATE TABLE format_cards (format TEXT NOT NULL, list TEXT NOT NULL, position INTEGER NOT NULL, name TEXT NOT NULL, PRIMARY KEY (format, list, position))",
                "CREATE TABLE brackets (list TEXT NOT NULL, value TEXT NOT NULL, PRIMARY KEY (list, value))",
                "CREATE TABLE booster_sets (code TEXT PRIMARY KEY, name TEXT NOT NULL, has_boosters INTEGER NOT NULL, num_common INTEGER NOT NULL, num_uncommon INTEGER NOT NULL, num_rare INTEGER NOT NULL, num_land INTEGER NOT NULL, ratio_mythic REAL NOT NULL, has_basic_lands INTEGER NOT NULL)",
                "CREATE TABLE cubes (name TEXT PRIMARY KEY, cards_json TEXT NOT NULL)",
                "INSERT INTO results (method, json) VALUES ('getBasicLandSets', '[]')",
                "INSERT INTO booster_sets VALUES ('FDN', 'Foundations', 1, 2, 1, 1, 0, 8.0, 1)",
                "INSERT INTO cards VALUES (1, 1, 1, 'Alpha Hero', 'FDN', '1', 1, 'MYTHIC', 'Creature', 'Human', 'Legendary', 3, 1, 1, 0, 0, 0, '', '', '')",
                "INSERT INTO cards VALUES (2, 2, 1, 'Common Bear', 'FDN', '2', 2, 'COMMON', 'Creature', 'Bear', '', 2, 16, 16, 0, 0, 0, '', '', '')",
                "INSERT INTO cards VALUES (3, 3, 1, 'Common Elf', 'FDN', '3', 3, 'COMMON', 'Creature', 'Elf', '', 1, 16, 16, 0, 0, 0, '', '', '')",
                "INSERT INTO cards VALUES (4, 4, 1, 'Uncommon Owl', 'FDN', '4', 4, 'UNCOMMON', 'Creature', 'Bird', '', 2, 2, 2, 0, 0, 0, '', '', '')",
            ] {
                sqlx::query(sql).execute(&mut db).await.unwrap();
            }
            let exp_json = json!([
                {"setCode": "PGRU", "name": "Guru", "releaseDate": 631238400000i64, "type": "PROMOTIONAL", "hasBoosters": false, "hasBasicLands": true},
                {"setCode": "FDN", "name": "Foundations", "releaseDate": 1731628800000i64, "type": "CORE", "hasBoosters": true, "hasBasicLands": true},
                {"setCode": "BBD", "name": "Battlebond", "releaseDate": 1528416000000i64, "type": "SUPPLEMENTAL", "hasBoosters": true, "hasBasicLands": true}
            ])
            .to_string();
            sqlx::query("INSERT INTO results (method, json) VALUES ('getExpansionSets', ?)")
                .bind(exp_json)
                .execute(&mut db)
                .await
                .unwrap();
        }
        let catalog = Catalog::open(&cat_path).await.unwrap();
        let sessions = SessionManager::in_memory(ServerConfig::default()).await.unwrap();
        let cm = CareerModesManager::in_memory(sessions).await.unwrap();
        let alice = Caller { user: Some("Alice".into()), account: true, connection: 1, ..Caller::default() };

        let Outcome::Result(shop_locked) = cm.call(&alice, &req("careerShop", vec![]), Some(&catalog)).await else {
            panic!("expected careerShop");
        };
        let locked_sets = shop_locked.as_array().unwrap();
        assert!(!locked_sets.iter().any(|s| s["setCode"] == "PGRU"), "Guru must be excluded");
        // FDN is gated by the Limited campaign chapter until unlocked in set_unlocks
        assert_eq!(locked_sets[0]["setCode"], json!("BBD"));
        assert_eq!(locked_sets[0]["category"], json!("commander"));
        assert_eq!(locked_sets[1]["setCode"], json!("FDN"));
        assert_eq!(locked_sets[1]["locked"], json!(true));
        assert_eq!(locked_sets[1]["unlockedBy"], json!("The Limited School: First steps"));

        // Unlock FDN and confirm it sorts newest-first ahead of BBD
        sqlx::query("INSERT INTO set_unlocks (user, set_code, at) VALUES ('alice', 'FDN', 1)")
            .execute(cm.pool())
            .await
            .unwrap();
        let Outcome::Result(shop) = cm.call(&alice, &req("careerShop", vec![]), Some(&catalog)).await else {
            panic!("expected careerShop");
        };
        let sets = shop.as_array().unwrap();
        assert_eq!(sets[0]["setCode"], json!("FDN"));
        assert_eq!(sets[0]["price"], json!(100));
        assert_eq!(sets[0]["locked"], json!(false));
        assert_eq!(sets[0]["category"], json!("standard"));
        assert_eq!(sets[0]["cover"]["name"], json!("Alpha Hero"));

        // Seed 1 pack token + 4 copies of Common Bear so 5th copy converts to coins
        cm.ensure_profile("Alice").await;
        sqlx::query("UPDATE profile SET coins = 200, pack_tokens = 1 WHERE user = 'alice'")
            .execute(cm.pool())
            .await
            .unwrap();
        sqlx::query("INSERT INTO cards (user, set_code, card_number, name, rarity, count) VALUES ('alice', 'FDN', '2', 'Common Bear', 'common', 4)")
            .execute(cm.pool())
            .await
            .unwrap();

        let Outcome::Result(pack) = cm.call(&alice, &req("careerBuyPack", vec![json!("FDN")]), Some(&catalog)).await
        else {
            panic!("expected careerBuyPack");
        };
        assert_eq!(pack["setCode"], json!("FDN"));
        assert_eq!(pack["profile"]["packTokens"], json!(0));
        let cards = pack["cards"].as_array().unwrap();
        assert!(!cards.is_empty());
        assert!(cards.iter().any(|c| c["name"] == "Common Bear" && c["convertedTo"] == "coins"));
        assert!(pack["profile"]["coins"].as_i64().unwrap() >= 205);

        let Outcome::Result(prog) = cm.call(&alice, &req("careerSetProgress", vec![]), Some(&catalog)).await else {
            panic!("expected careerSetProgress");
        };
        let p_arr = prog.as_array().unwrap();
        assert_eq!(p_arr[0]["setCode"], json!("FDN"));
        assert!(p_arr[0]["owned"].as_i64().unwrap() >= 1);
        assert_eq!(p_arr[0]["total"], json!(4));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn career_decks_migrates_named_decks_and_reads_java_decks() {
        use sqlx::sqlite::SqliteConnectOptions;
        use sqlx::ConnectOptions;

        let dir = std::env::temp_dir().join(format!("playmat-career-decks-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let db_path = dir.join("career.db");
        {
            let mut db =
                SqliteConnectOptions::new().filename(&db_path).create_if_missing(true).connect().await.unwrap();
            sqlx::query(
                "CREATE TABLE career_decks (user TEXT NOT NULL, id TEXT NOT NULL, name TEXT NOT NULL, \
                 deck TEXT NOT NULL, source TEXT, active INTEGER NOT NULL DEFAULT 0, updated INTEGER NOT NULL, \
                 format TEXT NOT NULL DEFAULT 'Constructed - Freeform', PRIMARY KEY (user, id))",
            )
            .execute(&mut db)
            .await
            .unwrap();
            sqlx::query(
                "CREATE TABLE career_named_decks (id VARCHAR PRIMARY KEY, player VARCHAR COLLATE NOCASE, \
                 name VARCHAR, format VARCHAR, deck TEXT, active INTEGER DEFAULT 0, updatedAt BIGINT)",
            )
            .execute(&mut db)
            .await
            .unwrap();
            sqlx::query(
                "INSERT INTO career_decks (user, id, name, deck, source, active, updated, format) \
                 VALUES ('zombirk', 'd1', 'Tokenheim', '{\"cards\":[]}', 'starter', 1, 100, 'Constructed - Freeform')",
            )
            .execute(&mut db)
            .await
            .unwrap();
            sqlx::query(
                "INSERT INTO career_named_decks (id, player, name, format, deck, active, updatedAt) \
                 VALUES ('d1', 'Zombirk', 'Tokenheim', 'Constructed - Freeform', '{\"cards\":[]}', 0, 100)",
            )
            .execute(&mut db)
            .await
            .unwrap();
            sqlx::query(
                "INSERT INTO career_named_decks (id, player, name, format, deck, active, updatedAt) \
                 VALUES ('d2', 'Zombirk', 'New Career deck', 'standard', '{\"cards\":[]}', 0, 200)",
            )
            .execute(&mut db)
            .await
            .unwrap();
        }
        let sessions = SessionManager::in_memory(ServerConfig::default()).await.unwrap();
        let cm = CareerModesManager::open(Some(&db_path), sessions).await.unwrap();
        let zombirk = Caller { user: Some("Zombirk".into()), account: true, connection: 1, ..Caller::default() };
        let Outcome::Result(decks) = cm.call(&zombirk, &req("careerDecks", vec![]), None).await else {
            panic!("expected careerDecks");
        };
        let arr = decks.as_array().unwrap();
        assert_eq!(arr.len(), 2);
        assert_eq!(arr[0]["id"], json!("d1"));
        assert_eq!(arr[0]["active"], json!(true));
        assert_eq!(arr[1]["id"], json!("d2"));
        assert_eq!(arr[1]["name"], json!("New Career deck"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn sky_pod_commander_pods_raid_boss_and_acquire_precon() {
        let dir = std::env::temp_dir().join(format!("playmat-cm-fixes-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let db_path = dir.join("career.db");
        let sessions = SessionManager::in_memory(ServerConfig::default()).await.unwrap();
        let lobby = LobbyManager::in_memory(sessions.clone(), crate::event::EventManager::new()).await.unwrap();
        let cm = CareerModesManager::open(Some(&db_path), sessions.clone()).await.unwrap().with_lobby(lobby.clone());
        let data_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../data/career");
        *cm.content.write().unwrap() = Arc::new(CareerData::load(Some(&data_dir), None));
        let alice = Caller { user: Some("Alice".into()), account: true, connection: 1, ..Caller::default() };

        // 1. careerCampaignDeck for commander/commander-4b returns Yuriko Ninjas.
        let Outcome::Result(sky_deck) =
            cm.call(&alice, &req("careerCampaignDeck", vec![json!("commander"), json!("commander-4b")]), None).await
        else {
            panic!("expected careerCampaignDeck result");
        };
        assert_eq!(sky_deck["name"], json!("Yuriko Ninjas"));

        // Seed prerequisites for commander campaign node commander-4b and tier 2/5 commander opponents
        for (camp, node) in [("five-paths", "white-5"), ("commander", "commander-4a")] {
            sqlx::query(
                "INSERT INTO campaign_nodes (user, campaign, node, done_at, choice) VALUES ('alice', ?, ?, 1, '')",
            )
            .bind(camp)
            .bind(node)
            .execute(&cm.pool)
            .await
            .unwrap();
        }
        let need_wins = crate::career::WINS_TO_UNLOCK_NEXT_TIER;
        let cmdr_opps = cm.content().commander_opponents.clone();
        let mut seeded_idx = 0i64;
        for tier in 1..=4 {
            let Some(opp_id) = cmdr_opps
                .iter()
                .find(|o| o.get("tier").and_then(Value::as_i64) == Some(tier))
                .and_then(|o| o.get("id").and_then(Value::as_str))
            else {
                continue;
            };
            for _ in 0..need_wins {
                seeded_idx += 1;
                sqlx::query(
                    "INSERT INTO payouts (match_key, user, at, opponent, won, coins, xp, note) \
                     VALUES (?, 'alice', 1, ?, 1, 10, 10, '')",
                )
                .bind(format!("seed-cmdr-{seeded_idx}"))
                .bind(opp_id)
                .execute(&cm.pool)
                .await
                .unwrap();
            }
        }

        // 2. careerCampaignPlay for Sky pod spawns Commander Free For All with 3 named AI opponents.
        let Outcome::Result(sky_play) =
            cm.call(&alice, &req("careerCampaignPlay", vec![json!("commander"), json!("commander-4b")]), None).await
        else {
            panic!("expected careerCampaignPlay result");
        };
        let sky_gid = sky_play["gameId"].as_str().unwrap();
        let sky_table = lobby.table_for_game(sky_gid).expect("sky pod table");
        assert_eq!(sky_table.game_type, "Commander Free For All");
        assert_eq!(sky_table.seats.len(), 4);
        assert_eq!(sky_table.seats[1].player_name.as_deref(), Some("Wyrmcaller Ossian"));
        assert_eq!(sky_table.seats[2].player_name.as_deref(), Some("Sister Calloway"));
        assert_eq!(sky_table.seats[3].player_name.as_deref(), Some("Itzel Sunrunner"));

        // 3. Commander pod (cmdr-pod-tribal) uses podDecks and podNames.
        let Outcome::Result(pod_play) =
            cm.call(&alice, &req("careerCommanderPlay", vec![json!("cmdr-pod-tribal")]), None).await
        else {
            panic!("expected careerCommanderPlay pod result");
        };
        let pod_table = lobby.table_for_game(pod_play["gameId"].as_str().unwrap()).expect("pod table");
        assert_eq!(pod_table.game_type, "Commander Free For All");
        assert_eq!(pod_table.seats[1].player_name.as_deref(), Some("Adeline's Vanguard"));
        assert_eq!(pod_table.seats[2].player_name.as_deref(), Some("Tin Street Mob"));
        assert_eq!(pod_table.seats[3].player_name.as_deref(), Some("Lathliss's Brood"));

        // 4. Raid boss (cmdr-raid-yuriko) keeps twists in setup.opponent.
        let Outcome::Result(raid_play) =
            cm.call(&alice, &req("careerCommanderPlay", vec![json!("cmdr-raid-yuriko")]), None).await
        else {
            panic!("expected careerCommanderPlay raid result");
        };
        let raid_table = lobby.table_for_game(raid_play["gameId"].as_str().unwrap()).expect("raid table");
        assert!(raid_table.options["setup"]["opponent"]["lifeBonus"].as_i64().unwrap_or(0) > 0);

        // 5. careerAcquirePrecon deducts 800 coins when not free, adds cards, and saves deck.
        sqlx::query(
            "INSERT OR REPLACE INTO profile (user, created, starter, coins) VALUES ('alice', 1, 'cmdr-starter', 1000)",
        )
        .execute(&cm.pool)
        .await
        .unwrap();
        let precon_id = cm
            .content()
            .starters
            .iter()
            .find(|s| {
                s.get("format").and_then(Value::as_str).is_some_and(|f| f.to_ascii_lowercase().contains("commander"))
                    || s.get("track").and_then(Value::as_str).is_some_and(|t| t.eq_ignore_ascii_case("commander"))
            })
            .and_then(|s| s.get("id").and_then(Value::as_str))
            .expect("commander starter")
            .to_string();
        sqlx::query("UPDATE profile SET starter = 'standard-starter' WHERE user = 'alice'")
            .execute(&cm.pool)
            .await
            .unwrap();
        sqlx::query("INSERT OR REPLACE INTO stats (user, counter, value) VALUES ('alice', 'commander_precon_gift', 1)")
            .execute(&cm.pool)
            .await
            .unwrap();
        let Outcome::Result(acq) = cm.call(&alice, &req("careerAcquirePrecon", vec![json!(precon_id)]), None).await
        else {
            panic!("expected careerAcquirePrecon result");
        };
        assert_eq!(acq["free"], json!(false));
        assert_eq!(acq["profile"]["coins"], json!(200));
        assert!(acq["deck"]["id"].as_str().is_some());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn career_blindspots_persistence_hall_masteries_export_import_and_mined_puzzles() {
        let sessions = SessionManager::in_memory(ServerConfig::default()).await.unwrap();
        let lobby = LobbyManager::in_memory(sessions.clone(), crate::event::EventManager::new()).await.unwrap();
        let games = crate::game_api::GameManager::new(std::env::temp_dir(), sessions.clone(), lobby.clone());
        let solo = crate::solo::SoloManager::in_memory(sessions.clone(), lobby.clone(), games).await.unwrap();
        let cm = CareerModesManager::in_memory(sessions.clone()).await.unwrap();
        cm.set_lobby(lobby);
        cm.set_solo_pool(solo.pool().clone());

        let data_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../data/career");
        *cm.content.write().unwrap() = Arc::new(CareerData::load(Some(&data_dir), None));

        let alice = Caller { user: Some("Alice".into()), connection: 1, ..Caller::default() };
        let bob = Caller { user: Some("Bob".into()), connection: 2, ..Caller::default() };
        let req = |method: &str, params: Vec<Value>| Request { id: Some(json!(1)), method: method.into(), params };

        // Ensure profile and seed stats/quests/achievements
        cm.ensure_profile("Alice").await;
        cm.add_stat("alice", "games_color_R", 9).await;
        cm.add_stat("alice", "games_mode_horde", 4).await;
        sqlx::query("INSERT INTO quests (user, slot, quest, progress, assigned) VALUES ('alice', 0, 'cast-red', 5, '2026-12-28')")
            .execute(&cm.pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO achievements (user, id, at) VALUES ('alice', 'first-win', 1234)")
            .execute(&cm.pool)
            .await
            .unwrap();

        // Masteries: 20 tracks, rank calculated from masteryRankGames ([3, 8, 15, ...])
        let Outcome::Result(mast) = cm.call(&alice, &req("careerMasteries", vec![]), None).await else {
            panic!("expected masteries");
        };
        let mast_arr = mast.as_array().unwrap();
        assert_eq!(mast_arr.len(), 20);
        let red = mast_arr.iter().find(|m| m["track"] == "color_R").unwrap();
        assert_eq!(red["games"], 9);
        assert_eq!(red["rank"], 2);
        assert_eq!(red["nextAt"], 15);

        // Hall returns real achievements, player count, rankNames, recent
        let Outcome::Result(hall) = cm.call(&alice, &req("careerHall", vec![]), None).await else {
            panic!("expected hall");
        };
        assert_eq!(hall["players"], 1);
        assert_eq!(hall["rankNames"].as_array().unwrap().len(), 7);
        assert!(!hall["achievements"].as_array().unwrap().is_empty());
        assert_eq!(hall["recent"].as_array().unwrap().len(), 1);

        // Quest tracker returns unfinished quests
        let Outcome::Result(qt) = cm.call(&alice, &req("careerQuestTracker", vec![json!("g1")]), None).await else {
            panic!("expected quest tracker");
        };
        assert_eq!(qt.as_array().unwrap().len(), 1);
        assert_eq!(qt[0]["before"], 5);

        // Mined puzzles read from solo.db
        sqlx::query(
            "INSERT INTO mined_puzzles (id, created, user, depth, source, puzzle) VALUES ('mp-1', 100, 'alice', 3, 'sim', ?)",
        )
        .bind(json!({"name": "Lethal Line", "text": "Win in one turn."}).to_string())
        .execute(solo.pool())
        .await
        .unwrap();
        let Outcome::Result(mp) = cm.call(&alice, &req("careerMinedPuzzles", vec![]), None).await else {
            panic!("expected mined puzzles");
        };
        assert_eq!(mp.as_array().unwrap().len(), 1);
        assert_eq!(mp[0]["id"], "mp-1");
        assert_eq!(mp[0]["name"], "Lethal Line");

        // Outcome recording persists puzzle, challenge, horde, archenemy, thg
        let now = now_ms();
        cm.record_mode_outcome("Alice", "puzzle", Some("puzzle:first-bolt"), true, 1, now).await;
        cm.record_mode_outcome("Alice", "challenge", Some("challenge:2026-W52"), true, 5, now).await;
        cm.record_mode_outcome("Alice", "horde", Some("horde:shamblers"), true, 10, now).await;
        cm.record_mode_outcome("Alice", "archenemy", Some("archenemy:hunt-tyrant"), true, 8, now).await;
        cm.record_mode_outcome("Alice", "thg", Some("thg:guild-clash"), true, 7, now).await;
        let pz_solved: Option<i64> =
            sqlx::query_scalar("SELECT solved_at FROM puzzle_results WHERE user = 'alice' AND puzzle = 'first-bolt'")
                .fetch_optional(&cm.pool)
                .await
                .unwrap();
        assert!(pz_solved.is_some());
        let Outcome::Result(archenemy) = cm.call(&alice, &req("careerArchenemy", vec![]), None).await else {
            panic!("expected archenemy");
        };
        assert!(archenemy["encounters"].as_array().unwrap().iter().any(|e| e["beaten"] == true));

        // Signed export & import roundtrip
        let Outcome::Result(Value::String(exported)) = cm.call(&alice, &req("careerExport", vec![]), None).await else {
            panic!("expected signed export string");
        };
        assert!(exported.starts_with("career1."));
        // Reject import for account that already has a Career
        assert!(matches!(
            cm.call(&alice, &req("careerImport", vec![json!(exported)]), None).await,
            Outcome::Error { .. }
        ));
        // Reject import for wrong account
        assert!(matches!(
            cm.call(&bob, &req("careerImport", vec![json!(exported)]), None).await,
            Outcome::Error { .. }
        ));
        // Reject tampered signature
        let tampered = format!("{exported}x");
        sqlx::query("DELETE FROM profile WHERE user = 'alice'").execute(&cm.pool).await.unwrap();
        assert!(matches!(
            cm.call(&alice, &req("careerImport", vec![json!(tampered)]), None).await,
            Outcome::Error { .. }
        ));
        // Valid import restores profile & stats
        let Outcome::Result(restored) = cm.call(&alice, &req("careerImport", vec![json!(exported)]), None).await else {
            panic!("expected valid import result");
        };
        assert!(restored["coins"].as_i64().unwrap() > 0);
        let red_games: i64 =
            sqlx::query_scalar("SELECT value FROM stats WHERE user = 'alice' AND counter = 'games_color_R'")
                .fetch_one(&cm.pool)
                .await
                .unwrap();
        assert_eq!(red_games, 9);
    }

    #[tokio::test]
    async fn buying_commander_precon_preserves_constructed_starter_deck() {
        let sessions = SessionManager::in_memory(ServerConfig::default()).await.unwrap();
        let lobby = LobbyManager::in_memory(sessions.clone(), crate::event::EventManager::new()).await.unwrap();
        let games = crate::game_api::GameManager::new(std::env::temp_dir(), sessions.clone(), lobby.clone());
        let solo = crate::solo::SoloManager::in_memory(sessions.clone(), lobby.clone(), games).await.unwrap();
        let cm = CareerModesManager::in_memory(sessions.clone()).await.unwrap();
        cm.set_lobby(lobby);
        cm.set_solo_pool(solo.pool().clone());

        let data_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../data/career");
        let data = CareerData::load(Some(&data_dir), None);
        let starter_id = data
            .starters
            .iter()
            .find(|s| !is_commander_starter(s))
            .and_then(|s| s.get("id").and_then(Value::as_str))
            .expect("60-card starter")
            .to_string();
        let precon_id = data
            .starters
            .iter()
            .find(|s| is_commander_starter(s))
            .and_then(|s| s.get("id").and_then(Value::as_str))
            .expect("commander precon")
            .to_string();
        *cm.content.write().unwrap() = Arc::new(data);

        // Simulate a player who started career with a 60-card starter before career_decks mirroring existed.
        sqlx::query("INSERT INTO profile (user, created, starter, coins) VALUES ('inari', 1, ?, 1000)")
            .bind(&starter_id)
            .execute(&cm.pool)
            .await
            .unwrap();

        let inari = Caller { user: Some("Inari".into()), connection: 1, ..Caller::default() };
        let req = |method: &str, params: Vec<Value>| Request { id: Some(json!(1)), method: method.into(), params };

        let Outcome::Result(_) = cm.call(&inari, &req("careerAcquirePrecon", vec![json!(precon_id)]), None).await
        else {
            panic!("expected careerAcquirePrecon result");
        };
        let Outcome::Result(decks) = cm.call(&inari, &req("careerDecks", vec![]), None).await else {
            panic!("expected careerDecks result");
        };
        let arr = decks.as_array().unwrap();
        assert_eq!(arr.len(), 2, "both 60-card starter and commander precon must exist: {arr:?}");
        assert!(arr
            .iter()
            .any(|d| d["source"] == json!(format!("starter:{starter_id}")) && d["active"] == json!(true)));
        assert!(arr.iter().any(|d| d["source"] == json!(format!("starter:{precon_id}"))
            && d["format"] == json!("Variant Magic - Commander")));
    }

    #[tokio::test]
    async fn career_modes_no_practice_custom_puzzle_pet_style_and_game_emote() {
        use crate::session::PushEvent;

        let dir = std::env::temp_dir().join(format!("playmat-cm-sec-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let db_path = dir.join("career.db");
        let sessions = SessionManager::in_memory(ServerConfig::default()).await.unwrap();
        let lobby = LobbyManager::in_memory(sessions.clone(), crate::event::EventManager::new()).await.unwrap();
        let games = crate::game_api::GameManager::new(std::env::temp_dir(), sessions.clone(), lobby.clone());
        let solo = crate::solo::SoloManager::in_memory(sessions.clone(), lobby.clone(), games).await.unwrap();
        let cm = CareerModesManager::open(Some(&db_path), sessions.clone()).await.unwrap().with_lobby(lobby.clone());
        cm.set_solo_pool(solo.pool().clone());
        sqlx::query(
            "INSERT INTO mined_puzzles (id, created, user, depth, source, puzzle) VALUES ('mp-1', 1, 'alice', 2, 'sim', ?)",
        )
        .bind(json!({"name": "Mined Test", "text": "Win."}).to_string())
        .execute(solo.pool())
        .await
        .unwrap();
        let data_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../data/career");
        *cm.content.write().unwrap() = Arc::new(CareerData::load(Some(&data_dir), None));

        let (tx_a, mut rx_a) = tokio::sync::mpsc::unbounded_channel();
        let (tx_b, mut rx_b) = tokio::sync::mpsc::unbounded_channel();
        let (tx_c, mut rx_c) = tokio::sync::mpsc::unbounded_channel();
        sessions.register_connection(1, "127.0.0.1", tx_a);
        sessions.register_connection(2, "127.0.0.1", tx_b);
        sessions.register_connection(3, "127.0.0.1", tx_c);
        let alice = Caller { user: Some("Alice".into()), account: true, connection: 1, ..Caller::default() };
        let bob = Caller { user: Some("Bob".into()), account: true, connection: 2, ..Caller::default() };
        let carol = Caller { user: Some("Carol".into()), account: true, connection: 3, ..Caller::default() };
        sessions.call(&alice, &req("connectUser", vec![json!("Alice"), json!(""), json!("s1")])).await;
        sessions.call(&bob, &req("connectUser", vec![json!("Bob"), json!(""), json!("s2")])).await;
        sessions.call(&carol, &req("connectUser", vec![json!("Carol"), json!(""), json!("s3")])).await;

        cm.ensure_profile("Alice").await;

        // #7: All career table launchers set noPractice = true
        let Outcome::Result(duel) = cm.call(&alice, &req("careerPlay", vec![json!("wren")]), None).await else {
            panic!("expected careerPlay");
        };
        let duel_t = lobby.table_for_game(duel["gameId"].as_str().unwrap()).unwrap();
        assert_eq!(duel_t.options["noPractice"], json!(true));

        let Outcome::Result(cmdr) =
            cm.call(&alice, &req("careerCommanderPlay", vec![json!("cmdr-ghalta")]), None).await
        else {
            panic!("expected careerCommanderPlay");
        };
        assert_eq!(lobby.table_for_game(cmdr["gameId"].as_str().unwrap()).unwrap().options["noPractice"], json!(true));

        let Outcome::Result(camp) =
            cm.call(&alice, &req("careerCampaignPlay", vec![json!("five-paths"), json!("white-1")]), None).await
        else {
            panic!("expected careerCampaignPlay");
        };
        assert_eq!(lobby.table_for_game(camp["gameId"].as_str().unwrap()).unwrap().options["noPractice"], json!(true));

        let Outcome::Result(pz) = cm.call(&alice, &req("careerPuzzlePlay", vec![json!("first-bolt")]), None).await
        else {
            panic!("expected careerPuzzlePlay");
        };
        assert_eq!(lobby.table_for_game(pz["gameId"].as_str().unwrap()).unwrap().options["noPractice"], json!(true));

        let Outcome::Result(dpz) = cm.call(&alice, &req("careerDailyPuzzlePlay", vec![]), None).await else {
            panic!("expected careerDailyPuzzlePlay");
        };
        assert_eq!(lobby.table_for_game(dpz["gameId"].as_str().unwrap()).unwrap().options["noPractice"], json!(true));

        let Outcome::Result(mpz) = cm.call(&alice, &req("careerMinedPuzzlePlay", vec![json!("mp-1")]), None).await
        else {
            panic!("expected careerMinedPuzzlePlay");
        };
        assert_eq!(lobby.table_for_game(mpz["gameId"].as_str().unwrap()).unwrap().options["noPractice"], json!(true));

        let Outcome::Result(horde) = cm.call(&alice, &req("careerHordePlay", vec![json!("shamblers")]), None).await
        else {
            panic!("expected careerHordePlay");
        };
        assert_eq!(lobby.table_for_game(horde["gameId"].as_str().unwrap()).unwrap().options["noPractice"], json!(true));

        let Outcome::Result(arch) =
            cm.call(&alice, &req("careerArchenemyPlay", vec![json!("hunt-tyrant")]), None).await
        else {
            panic!("expected careerArchenemyPlay");
        };
        assert_eq!(lobby.table_for_game(arch["gameId"].as_str().unwrap()).unwrap().options["noPractice"], json!(true));

        let Outcome::Result(thg) =
            cm.call(&alice, &req("careerThgPlay", vec![json!("guild-clash"), json!("boros-vanguard")]), None).await
        else {
            panic!("expected careerThgPlay");
        };
        assert_eq!(lobby.table_for_game(thg["gameId"].as_str().unwrap()).unwrap().options["noPractice"], json!(true));

        let Outcome::Result(ch) = cm.call(&alice, &req("careerChallengePlay", vec![]), None).await else {
            panic!("expected careerChallengePlay");
        };
        assert_eq!(lobby.table_for_game(ch["gameId"].as_str().unwrap()).unwrap().options["noPractice"], json!(true));

        let attempts_before: i64 = sqlx::query_scalar("SELECT attempts FROM challenge_results WHERE user = 'alice'")
            .fetch_one(&cm.pool)
            .await
            .unwrap();
        let custom_ch_deck = json!({
            "name": "Custom Freeform",
            "cards": [{ "name": "Mountain", "amount": 20 }],
            "sideboard": []
        });
        let Outcome::Result(ch_free) =
            cm.call(&alice, &req("careerChallengePlay", vec![Value::Null, custom_ch_deck]), None).await
        else {
            panic!("expected free-deck careerChallengePlay");
        };
        let free_t = lobby.table_for_game(ch_free["gameId"].as_str().unwrap()).unwrap();
        assert_eq!(free_t.options["career"]["kind"], json!("challenge-free"));
        let attempts_after: i64 = sqlx::query_scalar("SELECT attempts FROM challenge_results WHERE user = 'alice'")
            .fetch_one(&cm.pool)
            .await
            .unwrap();
        assert_eq!(attempts_after, attempts_before, "free-deck challenge must not record to leaderboard");

        // #14: Custom puzzles omit career payout block and skip rewards in record_mode_outcome
        let Outcome::Result(custom_pz) = cm
            .call(&alice, &req("careerPuzzleFilePlay", vec![json!({"id": "user-win", "name": "Free Win"})]), None)
            .await
        else {
            panic!("expected careerPuzzleFilePlay");
        };
        let custom_t = lobby.table_for_game(custom_pz["gameId"].as_str().unwrap()).unwrap();
        assert!(custom_t.options.get("career").is_none());
        let coins_before: i64 =
            sqlx::query_scalar("SELECT coins FROM profile WHERE user = 'alice'").fetch_one(&cm.pool).await.unwrap();
        cm.record_mode_outcome("Alice", "puzzle", Some("puzzle:custom:user-win"), true, 1, now_ms()).await;
        let coins_after: i64 =
            sqlx::query_scalar("SELECT coins FROM profile WHERE user = 'alice'").fetch_one(&cm.pool).await.unwrap();
        assert_eq!(coins_after, coins_before);
        let custom_row: Option<i64> =
            sqlx::query_scalar("SELECT 1 FROM puzzle_results WHERE user = 'alice' AND puzzle = 'custom:user-win'")
                .fetch_optional(&cm.pool)
                .await
                .unwrap();
        assert!(custom_row.is_none());

        // #15: rpc_career_set_pet_style checks pet ownership, valid style, and bond tier
        assert!(matches!(
            cm.call(&alice, &req("careerSetPetStyle", vec![json!("ember-fox"), json!("none")]), None).await,
            Outcome::Error { .. }
        ));
        sqlx::query("INSERT INTO unlocks (user, kind, item, at) VALUES ('alice', 'pet', 'ember-fox', 1)")
            .execute(&cm.pool)
            .await
            .unwrap();
        assert!(matches!(
            cm.call(&alice, &req("careerSetPetStyle", vec![json!("ember-fox"), json!("made-up")]), None).await,
            Outcome::Error { .. }
        ));
        assert!(matches!(
            cm.call(&alice, &req("careerSetPetStyle", vec![json!("ember-fox"), json!("crown")]), None).await,
            Outcome::Error { .. }
        ));
        sqlx::query(
            "INSERT INTO career_pets (player, petId, bond, style) VALUES ('Alice', 'ember-fox', 250, 'default')",
        )
        .execute(&cm.pool)
        .await
        .unwrap();
        let Outcome::Result(styled) =
            cm.call(&alice, &req("careerSetPetStyle", vec![json!("ember-fox"), json!("crown")]), None).await
        else {
            panic!("expected tier 3 crown style to succeed");
        };
        assert_eq!(styled["style"], json!("crown"));
        assert_eq!(styled["bond"], json!(250));
        assert!(matches!(
            cm.call(&alice, &req("careerSetPetStyle", vec![json!("ember-fox"), json!("astral-aura")]), None).await,
            Outcome::Error { .. }
        ));

        // #16: gameEmote checks seating, allowlist/unlocks, and scopes delivery to table participants + watchers
        while rx_a.try_recv().is_ok() {}
        while rx_b.try_recv().is_ok() {}
        while rx_c.try_recv().is_ok() {}
        let duel_gid = duel["gameId"].as_str().unwrap();
        let duel_tid = duel["tableId"].as_str().unwrap();

        // Non-seated player rejected
        assert_eq!(
            cm.call(&bob, &req("gameEmote", vec![json!(duel_gid), json!("hello")]), None).await,
            Outcome::Result(json!(false))
        );
        // Arbitrary / unowned emote rejected
        assert_eq!(
            cm.call(&alice, &req("gameEmote", vec![json!(duel_gid), json!("not-a-sticker")]), None).await,
            Outcome::Result(json!(false))
        );
        assert_eq!(
            cm.call(&alice, &req("gameEmote", vec![json!(duel_gid), json!("owl-sleepy")]), None).await,
            Outcome::Result(json!(false))
        );
        assert!(rx_a.try_recv().is_err() && rx_b.try_recv().is_err() && rx_c.try_recv().is_err());

        // Carol watches duel_tid; Bob does not
        let watch_res = lobby
            .call(&carol, &req("roomWatchTable", vec![json!("s3"), json!("main"), json!(duel_tid), json!("")]))
            .await;
        assert_eq!(watch_res, Outcome::Result(json!(true)), "carol should be able to watch duel table");
        while rx_c.try_recv().is_ok() {}

        assert_eq!(
            cm.call(&alice, &req("gameEmote", vec![json!(duel_gid), json!("hello")]), None).await,
            Outcome::Result(json!(true))
        );
        let PushEvent::Event(ev_a) = rx_a.try_recv().expect("seated sender receives emote") else {
            panic!("expected event for alice");
        };
        let PushEvent::Event(ev_c) = rx_c.try_recv().expect("watcher receives emote") else {
            panic!("expected event for carol");
        };
        assert_eq!(ev_a["method"], "GAME_EMOTE");
        assert_eq!(ev_a["data"]["emote"], "hello");
        assert_eq!(ev_c["method"], "GAME_EMOTE");
        assert!(rx_b.try_recv().is_err(), "uninvolved user must not receive GAME_EMOTE");

        // Unlocked paid emote set succeeds
        sqlx::query("INSERT INTO unlocks (user, kind, item, at) VALUES ('alice', 'emote', 'critters', 1)")
            .execute(&cm.pool)
            .await
            .unwrap();
        assert_eq!(
            cm.call(&alice, &req("gameEmote", vec![json!(duel_gid), json!("owl-sleepy")]), None).await,
            Outcome::Result(json!(true))
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn pass2_security_hardening_checks() {
        let sessions = SessionManager::in_memory(ServerConfig::default()).await.unwrap();
        let lobby = LobbyManager::in_memory(sessions.clone(), crate::event::EventManager::new()).await.unwrap();
        let cm = CareerModesManager::in_memory(sessions.clone()).await.unwrap().with_lobby(lobby.clone());
        let data_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../data/career");
        *cm.content.write().unwrap() = Arc::new(CareerData::load(Some(&data_dir), None));

        let alice = Caller { user: Some("Alice".into()), account: true, connection: 1, ..Caller::default() };

        // #15: Custom puzzle sets noCareerPayout = true
        let Outcome::Result(custom_pz) =
            cm.call(&alice, &req("careerPuzzleFilePlay", vec![json!({"id": "c-1", "name": "C1"})]), None).await
        else {
            panic!("expected careerPuzzleFilePlay");
        };
        assert_eq!(
            lobby.table_for_game(custom_pz["gameId"].as_str().unwrap()).unwrap().options["noCareerPayout"],
            json!(true)
        );

        // #15: Unknown official/mined puzzle returns error instead of fallback
        assert!(matches!(
            cm.call(&alice, &req("careerPuzzlePlay", vec![json!("does-not-exist")]), None).await,
            Outcome::Error { code, .. } if code == INVALID_PARAMS
        ));
        assert!(matches!(
            cm.call(&alice, &req("careerMinedPuzzlePlay", vec![json!("no-such-mined")]), None).await,
            Outcome::Error { code, .. } if code == INVALID_PARAMS
        ));

        // #15: Deck ownership enforced once profile.starter is set
        sqlx::query("INSERT OR REPLACE INTO profile (user, created, starter, coins) VALUES ('alice', 1, 'red', 500)")
            .execute(&cm.pool)
            .await
            .unwrap();
        sqlx::query(
            "INSERT INTO cards (user, set_code, card_number, name, rarity, count) VALUES ('alice', 'FDN', '1', 'Shock', 'COMMON', 2)",
        )
        .execute(&cm.pool)
        .await
        .unwrap();
        let unowned_deck = json!({"cards": [{"cardName": "Black Lotus", "amount": 1}]});
        assert!(matches!(
            cm.call(&alice, &req("careerSaveNamedDeck", vec![json!(""), json!("Cheat"), unowned_deck.clone()]), None)
                .await,
            Outcome::Error { .. }
        ));
        assert!(matches!(
            cm.call(&alice, &req("careerPlay", vec![json!("wren"), unowned_deck]), None).await,
            Outcome::Error { .. }
        ));
        let neg_deck = json!({"cards": [{"cardName": "Shock", "amount": 4}, {"cardName": "Shock", "amount": -2}]});
        assert!(matches!(
            cm.call(&alice, &req("careerSaveNamedDeck", vec![json!(""), json!("Neg"), neg_deck]), None).await,
            Outcome::Error { .. }
        ));
        let owned_deck = json!({"cards": [{"cardName": "Shock", "amount": 2}, {"cardName": "Mountain", "amount": 20}]});
        assert!(matches!(
            cm.call(&alice, &req("careerSaveNamedDeck", vec![json!(""), json!("Fair"), owned_deck]), None).await,
            Outcome::Result(_)
        ));

        // #15: Limited deck validation rejects draft phase, short decks, and unowned pool cards
        let draft_run = LimitedRunData {
            kind: "draft".into(),
            shape: "classic".into(),
            set_code: "FDN".into(),
            set_name: "Foundations".into(),
            phase: "draft".into(),
            round: 1,
            pick: 1,
            current_pack: Vec::new(),
            unopened: Vec::new(),
            pool: Vec::new(),
            added: Vec::new(),
            deck: json!([]),
            cards_kept: false,
            cube: false,
        };
        assert!(validate_limited_deck(&draft_run, &json!([{"cardName": "Mountain", "amount": 40}])).is_err());
        let mut play_run = draft_run;
        play_run.phase = "play".into();
        assert!(validate_limited_deck(&play_run, &json!([{"cardName": "Mountain", "amount": 39}])).is_err());
        assert!(validate_limited_deck(
            &play_run,
            &json!([{"cardName": "Mountain", "amount": 39}, {"cardName": "Ragavan, Nimble Pilferer", "amount": 1}]),
        )
        .is_err());
        assert!(validate_limited_deck(&play_run, &json!([{"cardName": "Mountain", "amount": 40}])).is_ok());

        // #15: Locked campaign / node / opponent tier rejected
        assert!(matches!(
            cm.call(&alice, &req("careerCampaignPlay", vec![json!("commander"), json!("commander-4b")]), None).await,
            Outcome::Error { code, .. } if code == NOT_AUTHORIZED
        ));
        assert!(matches!(
            cm.call(&alice, &req("careerCommanderPlay", vec![json!("cmdr-raid-yuriko")]), None).await,
            Outcome::Error { code, .. } if code == NOT_AUTHORIZED
        ));

        // #14: Gauntlet launch refuses duplicate active table for same run and includes node_id
        let Outcome::Result(g_started) = cm.call(&alice, &req("careerGauntletStart", vec![json!({})]), None).await
        else {
            panic!("expected gauntlet start");
        };
        let g_picks: Vec<Value> =
            g_started["offer"]["options"].as_array().unwrap().iter().take(2).map(|o| o["id"].clone()).collect();
        let Outcome::Result(g_picked) = cm.call(&alice, &req("careerGauntletPick", vec![json!(g_picks)]), None).await
        else {
            panic!("expected gauntlet pick");
        };
        let g_node = g_picked["choices"][0].as_str().unwrap().to_string();
        assert!(matches!(
            cm.call(&alice, &req("careerGauntletMove", vec![json!(g_node)]), None).await,
            Outcome::Result(_)
        ));
        let Outcome::Result(g_play) = cm.call(&alice, &req("careerGauntletPlay", vec![]), None).await else {
            panic!("expected first gauntlet play");
        };
        let opp_id = g_play["opponentId"].as_str().unwrap();
        assert!(opp_id.ends_with(&format!(":{g_node}")), "gauntlet opponentId must include node id: {opp_id}");
        assert!(matches!(
            cm.call(&alice, &req("careerGauntletPlay", vec![]), None).await,
            Outcome::Error { code, .. } if code == INVALID_PARAMS
        ));

        // #14: Atomic puzzle/challenge/horde/archenemy/thg outcomes do not double-pay coins
        let coins_before: i64 =
            sqlx::query_scalar("SELECT coins FROM profile WHERE user = 'alice'").fetch_one(&cm.pool).await.unwrap();
        cm.record_mode_outcome("Alice", "puzzle", Some("puzzle:first-bolt"), true, 1, now_ms()).await;
        let coins_once: i64 =
            sqlx::query_scalar("SELECT coins FROM profile WHERE user = 'alice'").fetch_one(&cm.pool).await.unwrap();
        cm.record_mode_outcome("Alice", "puzzle", Some("puzzle:first-bolt"), true, 1, now_ms()).await;
        let coins_twice: i64 =
            sqlx::query_scalar("SELECT coins FROM profile WHERE user = 'alice'").fetch_one(&cm.pool).await.unwrap();
        assert!(coins_once > coins_before);
        assert_eq!(coins_twice, coins_once, "puzzle reward must not double-pay");

        // #28c: runtime setting career = off disables CareerModesManager::call
        let admin = Caller { user: Some("Admin".into()), admin: true, connection: 9, ..Caller::default() };
        let _ = sessions.call(&admin, &req("adminSetSetting", vec![json!("career"), json!("off")])).await;
        assert!(matches!(
            cm.call(&alice, &req("careerState", vec![]), None).await,
            Outcome::Error { code, .. } if code == INVALID_PARAMS
        ));
    }

    #[tokio::test]
    async fn horde_detects_wire_commander_deck_and_thg_normalizes_enemies() {
        let sessions = SessionManager::in_memory(ServerConfig::default()).await.unwrap();
        let events = crate::event::EventManager::new();
        let lobby = LobbyManager::in_memory(sessions.clone(), events).await.unwrap();
        let cm = CareerModesManager::in_memory(sessions.clone()).await.unwrap().with_lobby(lobby.clone());
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        sessions.register_connection(42, "127.0.0.1", tx);
        let alice = Caller { user: Some("Alice".into()), ip: "127.0.0.1".into(), connection: 42, ..Caller::default() };
        sessions.call(&alice, &req("connectUser", vec![json!("Alice"), json!(""), json!("s42")])).await;

        // Wire-format Commander deck from web client: 99 cards in `cards`, 1 commander in `sideboard`, no `commanders` key.
        let wire_cmdr_deck = json!({
            "name": "Ghalta Stompy",
            "cards": [{"cardName": "Forest", "setCode": "FDN", "cardNumber": "280", "amount": 99}],
            "sideboard": [{"cardName": "Ghalta, Primal Hunger", "setCode": "RIX", "cardNumber": "130", "amount": 1}],
        });
        assert!(deck_has_commanders(&wire_cmdr_deck));

        let Outcome::Result(horde) = cm
            .call(
                &alice,
                &req("careerHordePlay", vec![json!("shamblers"), Value::Null, wire_cmdr_deck, json!(false)]),
                None,
            )
            .await
        else {
            panic!("expected careerHordePlay result");
        };
        let gid = horde["gameId"].as_str().unwrap();
        let table = lobby.table_for_game(gid).expect("table exists");
        assert_eq!(table.game_type, "Commander Two Player Duel");
        assert_eq!(table.options["setup"]["horde"]["playerLife"], json!(40));
        assert_eq!(table.options["setup"]["horde"]["life"], json!(40));
        assert_eq!(table.options["setup"]["horde"]["survive"], json!(12));
        assert_eq!(table.options["setup"]["horde"]["flip"], json!(2));

        // Verify the HOST_GAME event gives Alice her commander in `seats[0]["commanders"]`.
        let mut host_start = None;
        while let Ok(crate::session::PushEvent::Event(ev)) = rx.try_recv() {
            if ev["method"] == "HOST_GAME" {
                host_start = Some(ev);
            }
        }
        let host_start = host_start.expect("HOST_GAME event");
        assert_eq!(host_start["data"]["seats"][0]["commanders"], json!(["Ghalta, Primal Hunger"]));

        // Endless horde sets survive=0 so the engine reshuffles the graveyard.
        let Outcome::Result(endless) = cm
            .call(
                &alice,
                &req("careerHordePlay", vec![json!("shamblers"), Value::Null, Value::Null, json!(true)]),
                None,
            )
            .await
        else {
            panic!("expected endless careerHordePlay");
        };
        let egid = endless["gameId"].as_str().unwrap();
        assert_eq!(lobby.table_for_game(egid).unwrap().options["setup"]["horde"]["survive"], json!(0));

        // #688: careerThg returns `enemies` as string array of enemy names, not raw objects.
        let Outcome::Result(thg) = cm.call(&alice, &req("careerThg", vec![]), None).await else {
            panic!("expected careerThg");
        };
        let pairs = thg["pairs"].as_array().unwrap();
        assert!(!pairs.is_empty());
        for pair in pairs {
            let enemies = pair["enemies"].as_array().expect("enemies array");
            assert!(!enemies.is_empty());
            assert!(enemies.iter().all(|e| e.is_string()), "enemies must be strings, got: {enemies:?}");
        }
    }

    #[tokio::test]
    async fn horde_progress_counts_horde_turns_not_total_turns() {
        let sessions = SessionManager::in_memory(ServerConfig::default()).await.unwrap();
        let cm = CareerModesManager::in_memory(sessions.clone()).await.unwrap();
        let solo = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(SqliteConnectOptions::new().in_memory(true).shared_cache(false))
            .await
            .unwrap();
        sqlx::query(
            "CREATE TABLE `scores` (`mode` TEXT NOT NULL, `board` TEXT NOT NULL, `user` TEXT NOT NULL, \
             `v1` INTEGER, `v2` INTEGER, `attempts` INTEGER NOT NULL DEFAULT 0, `detail` TEXT, `at` INTEGER NOT NULL, \
             PRIMARY KEY (`mode`, `board`, `user`))",
        )
        .execute(&solo)
        .await
        .unwrap();
        cm.set_solo_pool(solo);
        let alice = Caller { user: Some("Alice".into()), ip: "127.0.0.1".into(), connection: 1, ..Caller::default() };
        cm.ensure_profile("Alice").await;

        let now = now_ms();
        // GH #713 scenarios: total turns exceed survive threshold, but Horde turns survived do not.
        cm.record_mode_outcome_with_summary(
            "Alice",
            "horde",
            Some("horde:goblin-rush"),
            false,
            8,
            &json!({"hordeTurns": 3, "hordeGoal": 7, "players": [{"life": 0}]}),
            now,
        )
        .await;
        cm.record_mode_outcome_with_summary(
            "Alice",
            "horde",
            Some("horde:elf-stampede"),
            false,
            14,
            &json!({"hordeTurns": 6, "hordeGoal": 10, "players": [{"life": 0}]}),
            now,
        )
        .await;
        cm.record_mode_outcome_with_summary(
            "Alice",
            "horde",
            Some("horde:vampire-bloodmoon"),
            false,
            11,
            &json!({"hordeTurns": 5, "hordeGoal": 9, "players": [{"life": 0}]}),
            now,
        )
        .await;

        let Outcome::Result(Value::Array(hordes)) = cm.call(&alice, &req("careerHordes", vec![]), None).await else {
            panic!("expected careerHordes");
        };
        let find = |id: &str| hordes.iter().find(|h| h["id"] == id).unwrap().clone();
        assert_eq!(find("goblin-rush")["beaten"], json!(false));
        assert_eq!(find("goblin-rush")["bestTurns"], json!(3));
        assert_eq!(find("elf-stampede")["beaten"], json!(false));
        assert_eq!(find("elf-stampede")["bestTurns"], json!(6));
        assert_eq!(find("vampire-bloodmoon")["beaten"], json!(false));
        assert_eq!(find("vampire-bloodmoon")["bestTurns"], json!(5));

        // Surviving all 7 Horde turns marks Goblin Rush beaten.
        cm.record_mode_outcome_with_summary(
            "Alice",
            "horde",
            Some("horde:goblin-rush"),
            true,
            16,
            &json!({"hordeTurns": 7, "hordeGoal": 7, "players": [{"life": 12}]}),
            now + 1,
        )
        .await;
        let Outcome::Result(Value::Array(hordes_after)) = cm.call(&alice, &req("careerHordes", vec![]), None).await
        else {
            panic!("expected careerHordes");
        };
        let goblin = hordes_after.iter().find(|h| h["id"] == "goblin-rush").unwrap();
        assert_eq!(goblin["beaten"], json!(true));
        assert_eq!(goblin["bestTurns"], json!(7));
        assert_eq!(goblin["bestLife"], json!(12));

        // GH #712: meeting survival goal in Endless mode marks CareerGameResult won with mode summary even if player later died.
        let endless_key = "horde-endless-712";
        sqlx::query(
            "INSERT INTO `progress_games` (`game_key`, `user`, `at`, `details`, `kind`, `won`, `coins`, `xp`, `reason`) \
             VALUES (?, 'alice', ?, ?, 'career', 0, 5, 25, 'horde')",
        )
        .bind(endless_key)
        .bind(now + 2)
        .bind(json!({"gameKey": endless_key, "kind": "career", "won": false, "coins": 5, "xp": 25}).to_string())
        .execute(&cm.pool)
        .await
        .unwrap();
        cm.record_mode_outcome_with_summary(
            "Alice",
            "horde",
            Some("horde:elf-stampede"),
            false,
            24,
            &json!({
                "gameKey": endless_key,
                "hordeTurns": 11,
                "hordeGoal": 10,
                "challengeWon": true,
                "playerDied": true,
                "players": [{"life": 0}]
            }),
            now + 2,
        )
        .await;
        let updated_details: String = sqlx::query_scalar("SELECT `details` FROM `progress_games` WHERE `game_key` = ?")
            .bind(endless_key)
            .fetch_one(&cm.pool)
            .await
            .unwrap();
        let parsed: Value = serde_json::from_str(&updated_details).unwrap();
        assert_eq!(parsed["won"], json!(true));
        assert_eq!(parsed["mode"]["kind"], json!("horde"));
        assert_eq!(parsed["mode"]["ref"], json!("elf-stampede"));
        assert!(
            parsed["mode"]["lines"][0].as_str().unwrap().contains("You survived 11 of the horde's turns (goal: 10)."),
            "unexpected horde mode line: {}",
            parsed["mode"]["lines"]
        );
    }
}
