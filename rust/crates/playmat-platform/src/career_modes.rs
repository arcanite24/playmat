//! Stage 3C: Remaining Career (14), CareerProgress (11), and CareerModes (33) RPCs = 58 RPCs.
//! Persists Career decks, profiles, Gauntlet runs, Career Limited runs, and pets in SQLite (`db/career.db`),
//! uses `limited.rs` for booster packs & draft coaching, and pushes `GAME_EMOTE` via `SessionManager`.

use crate::career_content::{CareerData, ContentPackReport};
use crate::catalog::Catalog;
use crate::limited::{
    auto_build_limited_deck, bot_pick_index, generate_booster, score_draft_pick, LimitedCard, SeededRng,
};
use crate::lobby::{LobbyManager, SeatLaunch};
use crate::session::{now_ms, SessionManager};
use playmat_protocol::handlers::Caller;
use playmat_protocol::jsonrpc::{Outcome, Request, INTERNAL_ERROR, INVALID_PARAMS, METHOD_NOT_FOUND, NOT_AUTHORIZED};
use serde_json::{json, Value};
use sqlx::sqlite::{SqliteConnectOptions, SqlitePool, SqlitePoolOptions};
use sqlx::Row;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, RwLock};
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
    "CREATE TABLE IF NOT EXISTS `career_pets` (`player` VARCHAR COLLATE NOCASE, `petId` VARCHAR, \
     `bond` INTEGER DEFAULT 0, `style` VARCHAR DEFAULT 'default', PRIMARY KEY(`player`, `petId`))",
    "CREATE TABLE IF NOT EXISTS `career_runs` (`player` VARCHAR COLLATE NOCASE, `mode` VARCHAR, \
     `state` TEXT, `updatedAt` BIGINT, PRIMARY KEY(`player`, `mode`))",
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

fn user_key(user: &str) -> String {
    user.to_lowercase()
}

struct LimitedRun {
    id: String,
    kind: String,
    set_code: String,
    phase: String,
    pack_num: usize,
    pick_num: usize,
    current_pack: Vec<LimitedCard>,
    unopened: Vec<Vec<LimitedCard>>,
    pool: Vec<LimitedCard>,
    deck: Value,
    wins: u32,
    losses: u32,
}

impl LimitedRun {
    fn to_json(&self) -> Value {
        json!({
            "id": self.id,
            "kind": self.kind,
            "setCode": self.set_code,
            "phase": self.phase,
            "packNum": self.pack_num,
            "pickNum": self.pick_num,
            "pack": self.current_pack.iter().map(|c| json!({"name": c.name, "setCode": c.set_code, "cardNumber": c.card_number, "rarity": c.rarity, "colors": c.colors})).collect::<Vec<_>>(),
            "pool": self.pool.iter().map(|c| json!({"name": c.name, "setCode": c.set_code, "cardNumber": c.card_number, "rarity": c.rarity, "colors": c.colors})).collect::<Vec<_>>(),
            "deck": self.deck,
            "wins": self.wins,
            "losses": self.losses,
        })
    }
}

pub struct CareerModesManager {
    pool: SqlitePool,
    sessions: Arc<SessionManager>,
    lobby: RwLock<Option<Arc<LobbyManager>>>,
    content_dir: Option<PathBuf>,
    packs_dir: RwLock<Option<PathBuf>>,
    content: RwLock<Arc<CareerData>>,
    limited_runs: Mutex<HashMap<String, LimitedRun>>,
    gauntlet_runs: Mutex<HashMap<String, Value>>,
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
        let content_dir = crate::career_content::resolve_career_dir();
        let data = CareerData::load(content_dir.as_deref(), None);
        Ok(Arc::new(Self {
            pool,
            sessions,
            lobby: RwLock::new(None),
            content_dir,
            packs_dir: RwLock::new(None),
            content: RwLock::new(Arc::new(data)),
            limited_runs: Mutex::new(HashMap::new()),
            gauntlet_runs: Mutex::new(HashMap::new()),
        }))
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
        match request.method.as_str() {
            // --- Career (14) ---
            "careerState" => self.rpc_career_state(user).await,
            "careerAcquirePrecon" => {
                let starter_id = p.first().and_then(Value::as_str).unwrap_or("").trim();
                self.ensure_profile(user).await;
                let data = self.content();
                let picked = if !starter_id.is_empty() {
                    data.starters
                        .iter()
                        .find(|s| s.get("id").and_then(Value::as_str) == Some(starter_id))
                        .or_else(|| data.starters.first())
                } else {
                    data.starters.first()
                };
                let resolved_id = picked
                    .and_then(|s| s.get("id").and_then(Value::as_str))
                    .unwrap_or(if starter_id.is_empty() { "starter-aggro" } else { starter_id });
                let cards_added = data
                    .starter_cards
                    .get(resolved_id)
                    .and_then(Value::as_array)
                    .map(|arr| arr.iter().filter_map(|c| c.get("amount").and_then(Value::as_i64)).sum::<i64>())
                    .unwrap_or(60);
                Outcome::Result(json!({"starterId": resolved_id, "acquired": true, "cardsAdded": cards_added}))
            }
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
            "careerCommanderOpponents" => {
                let data = self.content();
                if !data.commander_opponents.is_empty() {
                    let list: Vec<Value> = data
                        .commander_opponents
                        .iter()
                        .map(|o| {
                            let mut obj = o.clone();
                            let tier = o.get("tier").and_then(Value::as_i64).unwrap_or(1);
                            let tinfo = data.commander_tier_info(tier);
                            if let Some(m) = obj.as_object_mut() {
                                m.entry("format".to_string()).or_insert_with(|| json!("commander"));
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
                                m.entry("unlocked".to_string()).or_insert_with(|| json!(tier == 1));
                                m.entry("wins".to_string()).or_insert_with(|| json!(0));
                            }
                            obj
                        })
                        .collect();
                    Outcome::Result(Value::Array(list))
                } else {
                    Outcome::Result(json!([
                        {"id": "cmd-1", "name": "Archmage Talrand", "tier": 1, "colors": "U", "format": "commander"}
                    ]))
                }
            }
            "careerPlay" => self.rpc_career_play(user, p).await,
            "careerCommanderPlay" => self.rpc_career_commander_play(user, p).await,
            "careerShop" => self.rpc_career_shop(catalog),
            "careerBuyPack" => self.rpc_career_buy_pack(user, p, catalog).await,
            "careerExport" => self.rpc_career_export(user).await,
            "careerImport" => self.rpc_career_import(user, p).await,

            // --- CareerProgress (11) ---
            "careerDaily" => {
                Outcome::Result(json!({"claimed": false, "streak": 1, "rewardCoins": 100, "rewardXp": 50}))
            }
            "careerWeekly" => Outcome::Result(
                json!({"week": "current", "games": 0, "target": 15, "claimed": false, "rewardTokens": 1}),
            ),
            "careerMasteries" => Outcome::Result(json!([])),
            "careerHall" => {
                Outcome::Result(json!({"trophies": [], "stats": {"wins": 0, "games": 0, "puzzlesSolved": 0}}))
            }
            "careerPets" => self.rpc_career_pets(user).await,
            "careerSetPetStyle" => self.rpc_career_set_pet_style(user, p).await,
            "careerProfileOf" => self.rpc_career_profile_of(p).await,
            "careerQuestTracker" => Outcome::Result(json!([])),
            "careerRedeemSwarmCredits" => Outcome::Result(json!({"redeemed": 0, "coins": 0, "tokens": 0})),
            "careerSetProgress" => Outcome::Result(json!([])),
            "gameEmote" => {
                let game_id = p.first().and_then(Value::as_str).unwrap_or("");
                let emote = p.get(1).and_then(Value::as_str).unwrap_or("");
                if !game_id.is_empty() && !emote.is_empty() {
                    self.sessions.broadcast(json!({
                        "method": "GAME_EMOTE",
                        "objectId": game_id,
                        "data": {"player": user, "emote": emote, "at": now_ms()},
                    }));
                }
                Outcome::Result(Value::Bool(true))
            }

            // --- CareerModes (33) ---
            "careerCampaigns" => {
                let data = self.content();
                if !data.campaigns.is_empty() {
                    Outcome::Result(Value::Array(data.campaigns.clone()))
                } else {
                    Outcome::Result(json!([]))
                }
            }
            "careerCampaignDeck" => {
                let data = self.content();
                let cid = p.first().and_then(Value::as_str).unwrap_or("");
                let chapter_or_node = p.get(1).and_then(Value::as_str).unwrap_or("");
                let deck = data
                    .find_campaign(cid)
                    .and_then(|c| c.get("chapters").and_then(Value::as_array))
                    .and_then(|chapters| {
                        chapters
                            .iter()
                            .find(|ch| {
                                ch.get("id").and_then(Value::as_str) == Some(chapter_or_node)
                                    || ch.get("nodes").and_then(Value::as_array).is_some_and(|nodes| {
                                        nodes
                                            .iter()
                                            .any(|n| n.get("id").and_then(Value::as_str) == Some(chapter_or_node))
                                    })
                            })
                            .or_else(|| chapters.first())
                    })
                    .and_then(|ch| ch.get("deck").and_then(Value::as_str))
                    .and_then(|file| data.resolve_deck(file))
                    .unwrap_or_else(|| json!({"name": "Campaign Deck", "cards": [], "sideboard": []}));
                Outcome::Result(deck)
            }
            "careerCampaignChoose" => {
                Outcome::Result(json!({"xp": 25, "coins": 25, "nodeId": p.get(1).cloned().unwrap_or(Value::Null)}))
            }
            "careerPuzzles" => {
                let data = self.content();
                let list: Vec<Value> = data
                    .puzzles
                    .iter()
                    .map(|pz| {
                        let mut v = pz.clone();
                        if let Some(obj) = v.as_object_mut() {
                            obj.entry("objective".to_string()).or_insert_with(|| json!("win"));
                            obj.entry("solved".to_string()).or_insert_with(|| json!(false));
                        }
                        v
                    })
                    .collect();
                Outcome::Result(Value::Array(list))
            }
            "careerDailyPuzzle" => {
                let data = self.content();
                let (day, _) = crate::career::utc_day_and_week(now_ms());
                let mut pz = data.daily_puzzle(&day).cloned().unwrap_or_else(
                    || json!({"id": "daily-1", "name": "Daily Puzzle", "text": "Win this turn.", "objective": "win"}),
                );
                if let Some(obj) = pz.as_object_mut() {
                    obj.insert("day".into(), json!(day));
                    obj.entry("objective".to_string()).or_insert_with(|| json!("win"));
                    obj.entry("solved".to_string()).or_insert_with(|| json!(false));
                }
                Outcome::Result(pz)
            }
            "careerMinedPuzzles" => Outcome::Result(json!([])),
            "careerHordes" => {
                let data = self.content();
                Outcome::Result(Value::Array(data.hordes.clone()))
            }
            "careerArchenemy" => {
                let data = self.content();
                Outcome::Result(json!({
                    "schemes": data.schemes,
                    "encounters": data.archenemy_encounters,
                }))
            }
            "careerThg" => {
                let data = self.content();
                Outcome::Result(json!({
                    "pairs": data.thg_pairs,
                    "partners": data.thg_partners,
                }))
            }
            "metaLibrary" => {
                let data = self.content();
                Outcome::Result(Value::Array(data.meta_library.clone()))
            }
            "careerChallenge" => {
                let data = self.content();
                let (_, week) = crate::career::utc_day_and_week(now_ms());
                let mut ch = data.weekly_challenge(&week).cloned().unwrap_or_else(
                    || json!({"id": "weekly", "name": "Weekly Trial", "text": "Win the weekly trial."}),
                );
                if let Some(obj) = ch.as_object_mut() {
                    obj.insert("week".into(), json!(week));
                    obj.entry("completed".to_string()).or_insert_with(|| json!(false));
                }
                Outcome::Result(ch)
            }
            "careerCampaignPlay" => self.rpc_campaign_play(user, p).await,
            "careerPuzzlePlay" => self.rpc_puzzle_play(user, p).await,
            "careerDailyPuzzlePlay" => self.rpc_daily_puzzle_play(user).await,
            "careerPuzzleFilePlay" => self.rpc_puzzle_file_play(user, p).await,
            "careerMinedPuzzlePlay" => self.rpc_mined_puzzle_play(user, p).await,
            "careerHordePlay" => self.rpc_horde_play(user, p).await,
            "careerArchenemyPlay" => self.rpc_archenemy_play(user, p).await,
            "careerThgPlay" => self.rpc_thg_play(user, p).await,
            "careerChallengePlay" => self.rpc_challenge_play(user).await,

            // Gauntlet (6)
            "careerGauntlet" => {
                let run = self.gauntlet_runs.lock().unwrap().get(&user.to_lowercase()).cloned();
                let data = self.content();
                Outcome::Result(json!({
                    "active": run,
                    "history": [],
                    "config": data.gauntlet,
                }))
            }
            "careerGauntletStart" => {
                let data = self.content();
                let start_opts = p.first().and_then(Value::as_object);
                let commander = start_opts.and_then(|o| o.get("commander")).and_then(Value::as_bool).unwrap_or(false);
                let initial_deck = if !data.jumpstart_packs.is_empty() {
                    let mut combined_cards = Vec::new();
                    for (_, pack) in data.jumpstart_packs.iter().take(2) {
                        if let Some(arr) = pack.get("cards").and_then(Value::as_array) {
                            combined_cards.extend(arr.iter().cloned());
                        }
                    }
                    json!({"name": "Gauntlet Deck", "cards": combined_cards, "sideboard": []})
                } else {
                    default_limited_deck("R")
                };
                let relics = data.gauntlet.get("relics").and_then(Value::as_array).cloned().unwrap_or_default();
                let choices: Vec<Value> = if !relics.is_empty() {
                    relics
                        .iter()
                        .take(3)
                        .map(|r| {
                            json!({
                                "id": r.get("id").and_then(Value::as_str).unwrap_or("relic"),
                                "label": r.get("name").and_then(Value::as_str).unwrap_or("Relic"),
                                "text": r.get("text").and_then(Value::as_str).unwrap_or(""),
                            })
                        })
                        .collect()
                } else {
                    vec![
                        json!({"id": "opt-1", "label": "Add 2 Lightning Bolt"}),
                        json!({"id": "opt-2", "label": "Heal +5 starting life"}),
                    ]
                };
                let run = json!({
                    "id": uuid::Uuid::new_v4().to_string(),
                    "status": "active",
                    "commander": commander,
                    "floor": 1,
                    "wins": 0,
                    "lives": 2,
                    "currentNode": "n1",
                    "deck": initial_deck,
                    "nodes": [
                        {"id": "n1", "kind": "battle", "next": ["n2", "n3"]},
                        {"id": "n2", "kind": "reward", "next": ["n4"]},
                        {"id": "n3", "kind": "shop", "next": ["n4"]},
                        {"id": "n4", "kind": "boss", "next": []}
                    ],
                    "choices": choices,
                });
                self.gauntlet_runs.lock().unwrap().insert(user.to_lowercase(), run.clone());
                Outcome::Result(run)
            }
            "careerGauntletMove" => {
                let node_id = p.first().and_then(Value::as_str).unwrap_or("n2");
                let mut map = self.gauntlet_runs.lock().unwrap();
                let Some(run) = map.get_mut(&user.to_lowercase()) else {
                    return Outcome::error(INVALID_PARAMS, "No active gauntlet run");
                };
                run["currentNode"] = json!(node_id);
                run["floor"] = json!(run["floor"].as_i64().unwrap_or(1) + 1);
                Outcome::Result(run.clone())
            }
            "careerGauntletPick" => {
                let mut map = self.gauntlet_runs.lock().unwrap();
                let Some(run) = map.get_mut(&user.to_lowercase()) else {
                    return Outcome::error(INVALID_PARAMS, "No active gauntlet run");
                };
                run["picked"] = p.first().cloned().unwrap_or_else(|| json!([]));
                Outcome::Result(run.clone())
            }
            "careerGauntletPlay" => self.rpc_gauntlet_play(user).await,
            "careerGauntletAbandon" => {
                let mut run = self
                    .gauntlet_runs
                    .lock()
                    .unwrap()
                    .remove(&user.to_lowercase())
                    .unwrap_or_else(|| json!({"status": "abandoned"}));
                run["status"] = json!("abandoned");
                Outcome::Result(run)
            }

            // Career Limited (7)
            "careerLimited" => {
                let active = self.limited_runs.lock().unwrap().get(&user.to_lowercase()).map(LimitedRun::to_json);
                Outcome::Result(json!({"active": active, "history": []}))
            }
            "careerLimitedStart" => self.rpc_limited_start(user, p, catalog).await,
            "careerLimitedPick" => self.rpc_limited_pick(user, p),
            "careerLimitedCoach" => self.rpc_limited_coach(user),
            "careerLimitedDeck" => self.rpc_limited_deck(user, p),
            "careerLimitedPlay" => self.rpc_limited_play(user).await,
            "careerLimitedAbandon" => {
                let prev = self.limited_runs.lock().unwrap().remove(&user.to_lowercase());
                let mut out = prev.map(|r| r.to_json()).unwrap_or_else(|| json!({}));
                out["phase"] = json!("abandoned");
                Outcome::Result(out)
            }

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

    async fn rpc_career_state(&self, user: &str) -> Outcome {
        let key = user_key(user);
        self.ensure_profile(user).await;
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
            "SELECT `id` FROM `career_named_decks` WHERE LOWER(`player`) = ? AND `active` = 1 ORDER BY `updatedAt` DESC LIMIT 1",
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
        Outcome::Result(json!({
            "enabled": true,
            "started": true,
            "questPref": qpref,
            "profile": {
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
            }
        }))
    }

    async fn rpc_career_decks(&self, user: &str) -> Outcome {
        let rows = sqlx::query(
            "SELECT `id`, `name`, `format`, `deck`, `active`, `updatedAt` FROM `career_named_decks` \
             WHERE `player` = ? ORDER BY `updatedAt` DESC",
        )
        .bind(user)
        .fetch_all(&self.pool)
        .await
        .unwrap_or_default();
        let out: Vec<Value> = rows
            .iter()
            .map(|r| {
                let deck_raw: String = r.try_get(3).unwrap_or_else(|_| "{}".into());
                json!({
                    "id": r.try_get::<String, _>(0).unwrap_or_default(),
                    "name": r.try_get::<String, _>(1).unwrap_or_default(),
                    "format": r.try_get::<String, _>(2).unwrap_or_default(),
                    "deck": serde_json::from_str::<Value>(&deck_raw).unwrap_or_else(|_| json!({})),
                    "active": r.try_get::<i64, _>(4).unwrap_or(0) != 0,
                    "updatedAt": r.try_get::<i64, _>(5).unwrap_or(0),
                })
            })
            .collect();
        Outcome::Result(Value::Array(out))
    }

    async fn rpc_career_save_named_deck(&self, user: &str, params: &[Value]) -> Outcome {
        let id = params
            .first()
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
        let name = params.get(1).and_then(Value::as_str).unwrap_or("Career Deck").trim();
        let deck = params.get(2).cloned().unwrap_or_else(|| json!({"cards": [], "sideboard": []}));
        let activate = params.get(3).and_then(Value::as_bool).unwrap_or(false);
        let format = params.get(4).and_then(Value::as_str).unwrap_or("standard");
        let now = now_ms();
        if activate {
            let _ = sqlx::query("UPDATE `career_named_decks` SET `active` = 0 WHERE `player` = ?")
                .bind(user)
                .execute(&self.pool)
                .await;
        }
        let _ = sqlx::query(
            "INSERT OR REPLACE INTO `career_named_decks` (`id`, `player`, `name`, `format`, `deck`, `active`, `updatedAt`) \
             VALUES (?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&id)
        .bind(user)
        .bind(name)
        .bind(format)
        .bind(deck.to_string())
        .bind(i64::from(activate))
        .bind(now)
        .execute(&self.pool)
        .await;
        Outcome::Result(json!({
            "id": id,
            "name": name,
            "format": format,
            "deck": deck,
            "active": activate,
            "updatedAt": now,
        }))
    }

    async fn rpc_career_select_deck(&self, user: &str, params: &[Value]) -> Outcome {
        let id = params.first().and_then(Value::as_str).unwrap_or("");
        let _ = sqlx::query("UPDATE `career_named_decks` SET `active` = 0 WHERE `player` = ?")
            .bind(user)
            .execute(&self.pool)
            .await;
        let _ = sqlx::query("UPDATE `career_named_decks` SET `active` = 1 WHERE `id` = ? AND `player` = ?")
            .bind(id)
            .bind(user)
            .execute(&self.pool)
            .await;
        let row = sqlx::query(
            "SELECT `id`, `name`, `format`, `deck`, `updatedAt` FROM `career_named_decks` WHERE `id` = ? AND `player` = ?",
        )
        .bind(id)
        .bind(user)
        .fetch_optional(&self.pool)
        .await
        .ok()
        .flatten();
        match row {
            Some(r) => Outcome::Result(json!({
                "id": r.try_get::<String, _>(0).unwrap_or_default(),
                "name": r.try_get::<String, _>(1).unwrap_or_default(),
                "format": r.try_get::<String, _>(2).unwrap_or_default(),
                "deck": serde_json::from_str::<Value>(&r.try_get::<String, _>(3).unwrap_or_default()).unwrap_or_else(|_| json!({})),
                "active": true,
                "updatedAt": r.try_get::<i64, _>(4).unwrap_or(0),
            })),
            None => Outcome::error(INVALID_PARAMS, "Deck not found"),
        }
    }

    async fn rpc_career_delete_deck(&self, user: &str, params: &[Value]) -> Outcome {
        let id = params.first().and_then(Value::as_str).unwrap_or("");
        let deleted = sqlx::query("DELETE FROM `career_named_decks` WHERE `id` = ? AND `player` = ?")
            .bind(id)
            .bind(user)
            .execute(&self.pool)
            .await
            .map(|r| r.rows_affected() > 0)
            .unwrap_or(false);
        Outcome::Result(Value::Bool(deleted))
    }

    fn rpc_career_shop(&self, catalog: Option<&Catalog>) -> Outcome {
        let mut out = Vec::new();
        if let Some(cat) = catalog {
            if let Value::Array(arr) = cat.expansion_sets() {
                for s in arr.iter().take(24) {
                    out.push(json!({"code": s["code"], "name": s["name"], "price": 100}));
                }
            }
        }
        if out.is_empty() {
            out.push(json!({"code": "FDN", "name": "Foundations", "price": 100}));
        }
        Outcome::Result(Value::Array(out))
    }

    async fn rpc_career_buy_pack(&self, user: &str, params: &[Value], catalog: Option<&Catalog>) -> Outcome {
        let key = user_key(user);
        self.ensure_profile(user).await;
        let set_code = params.first().and_then(Value::as_str).unwrap_or("FDN");
        let coins: i64 = sqlx::query_scalar("SELECT `coins` FROM `profile` WHERE `user` = ?")
            .bind(&key)
            .fetch_one(&self.pool)
            .await
            .unwrap_or(0);
        if coins < 100 {
            return Outcome::error(INVALID_PARAMS, "Not enough coins (need 100)");
        }
        let _ = sqlx::query("UPDATE `profile` SET `coins` = `coins` - 100 WHERE `user` = ?")
            .bind(&key)
            .execute(&self.pool)
            .await;
        let mut cards = Vec::new();
        if let Some(cat) = catalog {
            if let Ok((info, pool)) = cat.booster_pool(set_code).await {
                let mut rng = SeededRng::new(now_ms() as u64);
                for c in generate_booster(&info, &pool, &mut rng) {
                    cards.push(
                        json!({"name": c.name, "setCode": c.set_code, "cardNumber": c.card_number, "rarity": c.rarity}),
                    );
                }
            }
        }
        Outcome::Result(json!({"setCode": set_code, "cards": cards, "coins": coins - 100}))
    }

    async fn rpc_career_export(&self, user: &str) -> Outcome {
        let state = self.rpc_career_state(user).await;
        let decks = self.rpc_career_decks(user).await;
        let exported = json!({
            "version": 1,
            "exportedAt": now_ms(),
            "state": match state { Outcome::Result(v) => v, _ => Value::Null },
            "decks": match decks { Outcome::Result(v) => v, _ => json!([]) },
        });
        Outcome::Result(Value::String(serde_json::to_string_pretty(&exported).unwrap_or_else(|_| "{}".into())))
    }

    async fn rpc_career_import(&self, user: &str, params: &[Value]) -> Outcome {
        let raw = params.first().and_then(Value::as_str).unwrap_or("");
        if serde_json::from_str::<Value>(raw).is_err() {
            return Outcome::error(INVALID_PARAMS, "Invalid Career export JSON");
        }
        self.ensure_profile(user).await;
        self.rpc_career_state(user).await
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
        let pet_id = params.first().and_then(Value::as_str).unwrap_or("").trim();
        let style = params.get(1).and_then(Value::as_str).unwrap_or("default").trim();
        if pet_id.is_empty() {
            return Outcome::error(INVALID_PARAMS, "petId is required");
        }
        let _ = sqlx::query(
            "INSERT INTO `career_pets` (`player`, `petId`, `bond`, `style`) VALUES (?, ?, 0, ?) \
             ON CONFLICT(`player`, `petId`) DO UPDATE SET `style` = excluded.`style`",
        )
        .bind(user)
        .bind(pet_id)
        .bind(style)
        .execute(&self.pool)
        .await;
        Outcome::Result(json!({"petId": pet_id, "bond": 0, "style": style}))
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

    async fn rpc_limited_start(&self, user: &str, params: &[Value], catalog: Option<&Catalog>) -> Outcome {
        let kind = params.first().and_then(Value::as_str).unwrap_or("draft").to_string();
        let set_code = params.get(1).and_then(Value::as_str).unwrap_or("FDN").to_string();
        let mut rng = SeededRng::new(now_ms() as u64);
        let mut packs: Vec<Vec<LimitedCard>> = Vec::new();
        let pack_count = if kind.eq_ignore_ascii_case("sealed") { 6 } else { 3 };
        if let Some(cat) = catalog {
            if let Ok((info, pool)) = cat.booster_pool(&set_code).await {
                for _ in 0..pack_count {
                    packs.push(generate_booster(&info, &pool, &mut rng));
                }
            }
        }
        if packs.is_empty() {
            for p in 0..pack_count {
                let pack = (0..15)
                    .map(|i| LimitedCard {
                        id: uuid::Uuid::new_v4().to_string(),
                        name: format!("Sample Card {}-{}", p + 1, i + 1),
                        set_code: set_code.clone(),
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
                        is_creature: i % 2 == 0,
                        is_land: false,
                    })
                    .collect();
                packs.push(pack);
            }
        }
        let run = if kind.eq_ignore_ascii_case("sealed") {
            let pool: Vec<LimitedCard> = packs.into_iter().flatten().collect();
            let built = auto_build_limited_deck(&pool, &set_code, &mut rng);
            LimitedRun {
                id: uuid::Uuid::new_v4().to_string(),
                kind,
                set_code,
                phase: "build".into(),
                pack_num: pack_count,
                pick_num: 0,
                current_pack: Vec::new(),
                unopened: Vec::new(),
                pool,
                deck: json!({"cards": built.main.iter().map(|c| &c.name).collect::<Vec<_>>(), "sideboard": built.sideboard.iter().map(|c| &c.name).collect::<Vec<_>>()}),
                wins: 0,
                losses: 0,
            }
        } else {
            let first = packs.remove(0);
            LimitedRun {
                id: uuid::Uuid::new_v4().to_string(),
                kind,
                set_code,
                phase: "draft".into(),
                pack_num: 1,
                pick_num: 1,
                current_pack: first,
                unopened: packs,
                pool: Vec::new(),
                deck: json!({"cards": [], "sideboard": []}),
                wins: 0,
                losses: 0,
            }
        };
        let out = run.to_json();
        self.limited_runs.lock().unwrap().insert(user.to_lowercase(), run);
        Outcome::Result(out)
    }

    fn rpc_limited_pick(&self, user: &str, params: &[Value]) -> Outcome {
        let idx = params.first().and_then(Value::as_u64).unwrap_or(0) as usize;
        let mut map = self.limited_runs.lock().unwrap();
        let Some(run) = map.get_mut(&user.to_lowercase()) else {
            return Outcome::error(INVALID_PARAMS, "No active Career Limited run");
        };
        if idx >= run.current_pack.len() {
            return Outcome::error(INVALID_PARAMS, "Pick index out of range");
        }
        let picked = run.current_pack.remove(idx);
        run.pool.push(picked);
        // Simulate one wheel pick removed from pack
        if !run.current_pack.is_empty() {
            let bot_i = bot_pick_index(&run.current_pack, &[]);
            run.current_pack.remove(bot_i);
        }
        if run.current_pack.is_empty() {
            if let Some(next_pack) = run.unopened.first().cloned() {
                run.unopened.remove(0);
                run.pack_num += 1;
                run.pick_num = 1;
                run.current_pack = next_pack;
            } else {
                run.phase = "build".into();
                let mut rng = SeededRng::new(now_ms() as u64);
                let built = auto_build_limited_deck(&run.pool, &run.set_code, &mut rng);
                run.deck = json!({"cards": built.main.iter().map(|c| &c.name).collect::<Vec<_>>(), "sideboard": built.sideboard.iter().map(|c| &c.name).collect::<Vec<_>>()});
            }
        } else {
            run.pick_num += 1;
        }
        Outcome::Result(run.to_json())
    }

    fn rpc_limited_coach(&self, user: &str) -> Outcome {
        let map = self.limited_runs.lock().unwrap();
        let Some(run) = map.get(&user.to_lowercase()) else {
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

    fn rpc_limited_deck(&self, user: &str, params: &[Value]) -> Outcome {
        let mut map = self.limited_runs.lock().unwrap();
        let Some(run) = map.get_mut(&user.to_lowercase()) else {
            return Outcome::error(INVALID_PARAMS, "No active Career Limited run");
        };
        run.deck = params.first().cloned().unwrap_or_else(|| json!({}));
        run.phase = "play".into();
        Outcome::Result(run.to_json())
    }

    fn require_lobby(&self) -> Result<Arc<LobbyManager>, Outcome> {
        self.lobby
            .read()
            .unwrap()
            .clone()
            .ok_or_else(|| Outcome::error(INTERNAL_ERROR, "Lobby manager is not configured"))
    }

    async fn resolve_player_deck(&self, user: &str, provided: Option<&Value>, commander: bool) -> Value {
        if let Some(deck) = provided.filter(|v| deck_has_cards(v)) {
            return deck.clone();
        }
        let row: Option<String> = sqlx::query_scalar(
            "SELECT `deck` FROM `career_named_decks` WHERE LOWER(`player`) = ? ORDER BY `active` DESC, `updatedAt` DESC LIMIT 1",
        )
        .bind(user_key(user))
        .fetch_optional(&self.pool)
        .await
        .ok()
        .flatten();
        if let Some(raw) = row {
            if let Ok(parsed) = serde_json::from_str::<Value>(&raw) {
                if deck_has_cards(&parsed) {
                    return parsed;
                }
            }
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
        let _ = colors;
        let eff_skill = if adaptive { 5 } else { skill };
        let player_deck = self.resolve_player_deck(user, params.get(1), false).await;
        let mut setup = json!({ "personality": personality });
        if let Some(tw) = twists.filter(|v| v.is_object()) {
            setup["opponent"] = tw;
        }
        let options = json!({
            "rollbackTurnsAllowed": false,
            "aiSkill": eff_skill,
            "career": {
                "user": user,
                "kind": "duel",
                "opponent": opp_id,
                "tier": tier,
            },
            "setup": setup,
        });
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
                "warm": [],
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
        let (opp_name, tier, skill, opp_deck, personality, is_pod) = if let Some(o) = opp {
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
            let is_pod = o.get("pod").and_then(Value::as_bool).unwrap_or_else(|| opp_id.contains("pod"));
            (name, tier, skill, deck, personality, is_pod)
        } else {
            let (name, commander_name, tier, skill, colors, is_pod) = commander_opponent_spec(opp_id);
            (
                name.to_string(),
                tier,
                skill,
                default_commander_deck(commander_name, colors),
                json!({"aggression": 30, "risk": 15, "patience": 0}),
                is_pod,
            )
        };
        let player_deck = self.resolve_player_deck(user, params.get(1), true).await;
        let eff_skill = if adaptive { 5 } else { skill };
        let ai_seats = if is_pod {
            let mut seats = vec![(opp_name.clone(), eff_skill, opp_deck)];
            for extra in
                data.commander_opponents.iter().filter(|o| o.get("id").and_then(Value::as_str) != Some(opp_id)).take(2)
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
        } else {
            vec![(opp_name.clone(), eff_skill, opp_deck)]
        };
        let game_type = if is_pod { "Commander Free For All" } else { "Commander Two Player Duel" };
        let options = json!({
            "rollbackTurnsAllowed": false,
            "startingLife": 40,
            "aiSkill": eff_skill,
            "attackOption": if is_pod { "MULTIPLE" } else { "" },
            "career": {
                "user": user,
                "kind": "commander",
                "opponent": opp_id,
                "tier": tier,
            },
            "setup": {
                "pod": is_pod,
                "personality": personality,
            },
        });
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
                "warm": [],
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
        let (title, game_type, deck_type, player_deck, opp_name, opp_skill, opp_deck, twists) =
            if let Some((camp, chapter, node)) = found {
                let camp_name = camp.get("name").and_then(Value::as_str).unwrap_or(campaign_id);
                let node_name = node.get("name").and_then(Value::as_str).unwrap_or(node_id);
                let gtype = camp.get("gameType").and_then(Value::as_str).unwrap_or("Two Player Duel").to_string();
                let dtype =
                    camp.get("deckType").and_then(Value::as_str).unwrap_or("Constructed - Freeform").to_string();
                let is_cmdr = gtype.to_ascii_lowercase().contains("commander");
                let pdeck = node
                    .get("playerDeck")
                    .and_then(Value::as_str)
                    .or_else(|| chapter.get("deck").and_then(Value::as_str))
                    .and_then(|f| data.resolve_deck(f))
                    .unwrap_or_else(|| {
                        default_constructed_deck(chapter.get("color").and_then(Value::as_str).unwrap_or("W"))
                    });
                let opp_obj = node.get("opponent");
                let oname =
                    opp_obj.and_then(|o| o.get("name")).and_then(Value::as_str).unwrap_or(node_name).to_string();
                let oskill = opp_obj.and_then(|o| o.get("skill")).and_then(Value::as_i64).unwrap_or(4);
                let odeck = opp_obj
                    .and_then(|o| o.get("deck"))
                    .and_then(Value::as_str)
                    .and_then(|f| data.resolve_deck(f))
                    .unwrap_or_else(|| {
                        if is_cmdr {
                            default_commander_deck("Ghalta, Primal Hunger", "G")
                        } else {
                            default_constructed_deck("GW")
                        }
                    });
                let tw = opp_obj.and_then(|o| o.get("twists")).cloned();
                (format!("{camp_name}: {node_name}"), gtype, dtype, pdeck, oname, oskill, odeck, tw)
            } else {
                let pdeck = self.resolve_player_deck(user, None, false).await;
                (
                    format!("Campaign: {campaign_id} ({node_id})"),
                    "Two Player Duel".into(),
                    "Constructed - Freeform".into(),
                    pdeck,
                    format!("Guildmage ({node_id})"),
                    4,
                    default_constructed_deck("GW"),
                    None,
                )
            };

        let is_cmdr = game_type.to_ascii_lowercase().contains("commander");
        let mut options = json!({
            "rollbackTurnsAllowed": false,
            "aiSkill": opp_skill,
            "career": {
                "user": user,
                "kind": "campaign",
                "opponent": key,
                "tier": 1,
            },
        });
        if is_cmdr {
            options["startingLife"] = json!(40);
        }
        if let Some(tw) = twists.filter(|v| v.is_object()) {
            options["setup"] = json!({ "opponent": tw });
        }
        match self.launch_mode_match(
            user,
            &title,
            &game_type,
            &deck_type,
            options,
            player_deck,
            vec![(opp_name, opp_skill, opp_deck)],
        ) {
            Ok((table_id, game_id)) => Outcome::Result(json!({
                "tableId": table_id,
                "gameId": game_id,
                "opponentId": format!("campaign:{campaign_id}:{node_id}"),
                "mode": "careerCampaignPlay",
                "warm": [],
            })),
            Err(err) => err,
        }
    }

    fn launch_puzzle_table(&self, user: &str, ref_id: &str, mode: &str, puzzle: Value) -> Outcome {
        let placeholder_you = placeholder_deck("Plains");
        let placeholder_opp = placeholder_deck("Swamp");
        let puzzle_name = puzzle.get("name").and_then(Value::as_str).unwrap_or("Puzzle").to_string();
        let options = json!({
            "rollbackTurnsAllowed": false,
            "aiSkill": 4,
            "noAdvice": "Puzzles do not allow hints.",
            "career": {
                "user": user,
                "kind": "puzzle",
                "opponent": ref_id,
                "tier": 1,
            },
            "setup": {
                "puzzle": puzzle,
            },
        });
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

    async fn rpc_puzzle_play(&self, user: &str, params: &[Value]) -> Outcome {
        self.ensure_profile(user).await;
        let data = self.content();
        let puzzle_id = params.first().and_then(Value::as_str).filter(|s| !s.trim().is_empty()).unwrap_or("first-bolt");
        let puzzle = data
            .find_puzzle(puzzle_id)
            .or_else(|| data.puzzles.first())
            .map(normalize_puzzle_file)
            .unwrap_or_else(|| builtin_puzzle(puzzle_id));
        self.launch_puzzle_table(user, &format!("puzzle:{puzzle_id}"), "careerPuzzlePlay", puzzle)
    }

    async fn rpc_daily_puzzle_play(&self, user: &str) -> Outcome {
        self.ensure_profile(user).await;
        let data = self.content();
        let (day, _) = crate::career::utc_day_and_week(now_ms());
        let puzzle = data.daily_puzzle(&day).map(normalize_puzzle_file).unwrap_or_else(|| builtin_puzzle("first-bolt"));
        self.launch_puzzle_table(user, &format!("puzzle:daily:{day}"), "careerDailyPuzzlePlay", puzzle)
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
        self.ensure_profile(user).await;
        let data = self.content();
        let puzzle_id = params.first().and_then(Value::as_str).filter(|s| !s.trim().is_empty()).unwrap_or("mined-1");
        let mut puzzle = data
            .find_puzzle(puzzle_id)
            .or_else(|| data.puzzles.first())
            .map(normalize_puzzle_file)
            .unwrap_or_else(|| builtin_puzzle(puzzle_id));
        puzzle["name"] = json!(format!("Mined Puzzle ({puzzle_id})"));
        self.launch_puzzle_table(user, &format!("puzzle:mined:{puzzle_id}"), "careerMinedPuzzlePlay", puzzle)
    }

    async fn rpc_horde_play(&self, user: &str, params: &[Value]) -> Outcome {
        self.ensure_profile(user).await;
        let data = self.content();
        let horde_id = params.first().and_then(Value::as_str).filter(|s| !s.trim().is_empty()).unwrap_or("shamblers");
        let custom_deck = params.get(2);
        let endless = params.get(3).and_then(Value::as_bool).unwrap_or(false);
        let player_deck = self.resolve_player_deck(user, custom_deck, false).await;
        let commander = deck_has_commanders(&player_deck);
        let (horde_name, survive, flip, ramp_every, life, horde_deck) =
            if let Some(h) = data.find_horde(horde_id).or_else(|| data.hordes.first()) {
                let name = h.get("name").and_then(Value::as_str).unwrap_or("The Shambling Tide").to_string();
                let surv = if endless { 999 } else { h.get("survive").and_then(Value::as_i64).unwrap_or(8) };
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
        let eff_survive = if endless {
            999
        } else if commander {
            survive.max(12)
        } else {
            survive
        };
        let eff_life = if commander { life.max(40) } else { life };
        let game_type = if commander { "Commander Two Player Duel" } else { "Two Player Duel" };
        let deck_type = if commander { "Constructed - Commander" } else { "Constructed - Freeform" };
        let options = json!({
            "rollbackTurnsAllowed": false,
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
                    "flip": flip,
                    "rampEvery": ramp_every,
                    "life": eff_life,
                    "playerLife": if commander { 40 } else { 20 },
                }
            },
        });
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
                "warm": [],
            })),
            Err(err) => err,
        }
    }

    async fn rpc_archenemy_play(&self, user: &str, params: &[Value]) -> Outcome {
        self.ensure_profile(user).await;
        let data = self.content();
        let encounter_id =
            params.first().and_then(Value::as_str).filter(|s| !s.trim().is_empty()).unwrap_or("hunt-tyrant");
        let custom_deck = params.get(2);
        let plane_chase = params.get(3).and_then(Value::as_bool).unwrap_or(false);
        let player_deck = self.resolve_player_deck(user, custom_deck, false).await;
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
                "warm": [],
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
        let custom_deck = params.get(3);
        let plane_chase = params.get(4).and_then(Value::as_bool).unwrap_or(false);
        let player_deck = self.resolve_player_deck(user, custom_deck, false).await;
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
                "warm": [],
            })),
            Err(err) => err,
        }
    }

    async fn rpc_challenge_play(&self, user: &str) -> Outcome {
        self.ensure_profile(user).await;
        let data = self.content();
        let (_, week) = crate::career::utc_day_and_week(now_ms());
        let ch = data.weekly_challenge(&week);
        let (ch_name, player_deck, opp_name, opp_skill, opp_deck, twists) = if let Some(c) = ch {
            let name = c.get("name").and_then(Value::as_str).unwrap_or("Weekly Trial").to_string();
            let pdeck = c
                .get("playerDeck")
                .and_then(Value::as_str)
                .and_then(|f| data.resolve_deck(f))
                .unwrap_or_else(|| default_constructed_deck("R"));
            let opp = c.get("opponent");
            let oname = opp.and_then(|o| o.get("name")).and_then(Value::as_str).unwrap_or("Trial Warden").to_string();
            let oskill = opp.and_then(|o| o.get("skill")).and_then(Value::as_i64).unwrap_or(6);
            let odeck = opp
                .and_then(|o| o.get("deck"))
                .and_then(Value::as_str)
                .and_then(|f| data.resolve_deck(f))
                .unwrap_or_else(|| default_constructed_deck("G"));
            let tw = opp.and_then(|o| o.get("twists")).cloned();
            (name, pdeck, oname, oskill, odeck, tw)
        } else {
            (
                format!("Weekly Trial ({week})"),
                default_constructed_deck("R"),
                "Trial Warden".into(),
                6,
                default_constructed_deck("G"),
                None,
            )
        };
        let mut options = json!({
            "rollbackTurnsAllowed": false,
            "aiSkill": opp_skill,
            "career": {
                "user": user,
                "kind": "challenge",
                "opponent": format!("challenge:{week}"),
                "tier": 2,
            },
        });
        if let Some(tw) = twists.filter(|v| v.is_object()) {
            options["setup"] = json!({ "opponent": tw });
        }
        match self.launch_mode_match(
            user,
            &format!("Weekly Trial: {ch_name}"),
            "Two Player Duel",
            "Constructed - Freeform",
            options,
            player_deck,
            vec![(opp_name, opp_skill, opp_deck)],
        ) {
            Ok((table_id, game_id)) => Outcome::Result(json!({
                "tableId": table_id,
                "gameId": game_id,
                "opponentId": format!("challenge:{week}"),
                "mode": "careerChallengePlay",
                "warm": [],
            })),
            Err(err) => err,
        }
    }

    async fn rpc_gauntlet_play(&self, user: &str) -> Outcome {
        self.ensure_profile(user).await;
        let data = self.content();
        let run = self.gauntlet_runs.lock().unwrap().get(&user.to_lowercase()).cloned();
        let Some(run) = run else {
            return Outcome::error(INVALID_PARAMS, "No active gauntlet run");
        };
        let run_id = run["id"].as_str().unwrap_or("gauntlet").to_string();
        let floor = run["floor"].as_i64().unwrap_or(1).max(1);
        let commander = run["commander"].as_bool().unwrap_or(false);
        let player_deck = if deck_has_cards(&run["deck"]) { run["deck"].clone() } else { default_limited_deck("R") };
        let (boss_name, boss_skill, boss_deck, twists) =
            if let Some(boss) = data.gauntlet_boss(floor as usize, commander) {
                let name = boss.get("name").and_then(Value::as_str).unwrap_or("Gauntlet Boss").to_string();
                let skill = boss.get("skill").and_then(Value::as_i64).unwrap_or((3 + floor).clamp(3, 9));
                let deck = boss
                    .get("deck")
                    .and_then(Value::as_str)
                    .and_then(|f| data.resolve_deck(f))
                    .unwrap_or_else(|| default_limited_deck(if floor % 2 == 0 { "B" } else { "G" }));
                let tw = boss.get("twists").cloned();
                (name, skill, deck, tw)
            } else {
                (
                    format!("Gauntlet Boss (Floor {floor})"),
                    (3 + floor).clamp(3, 9),
                    default_limited_deck(if floor % 2 == 0 { "B" } else { "G" }),
                    None,
                )
            };
        let mut options = json!({
            "rollbackTurnsAllowed": false,
            "limited": !commander,
            "aiSkill": boss_skill,
            "career": {
                "user": user,
                "kind": "gauntlet",
                "opponent": format!("gauntlet:{run_id}"),
                "tier": floor,
            },
        });
        if commander {
            options["startingLife"] = json!(40);
        }
        if let Some(tw) = twists.filter(|v| v.is_object()) {
            options["setup"] = json!({ "opponent": tw });
        }
        let game_type = if commander { "Commander Two Player Duel" } else { "Two Player Duel" };
        let deck_type = if commander { "Constructed - Commander" } else { "Limited" };
        match self.launch_mode_match(
            user,
            &format!("Gauntlet Floor {floor}: {user} vs {boss_name}"),
            game_type,
            deck_type,
            options,
            player_deck,
            vec![(boss_name, boss_skill, boss_deck)],
        ) {
            Ok((table_id, game_id)) => Outcome::Result(json!({
                "tableId": table_id,
                "gameId": game_id,
                "opponentId": format!("gauntlet:{run_id}"),
                "warm": [],
            })),
            Err(err) => err,
        }
    }

    async fn rpc_limited_play(&self, user: &str) -> Outcome {
        self.ensure_profile(user).await;
        let run_info = {
            let map = self.limited_runs.lock().unwrap();
            map.get(&user.to_lowercase()).map(|r| (r.id.clone(), r.set_code.clone(), r.deck.clone(), r.wins, r.losses))
        };
        let Some((run_id, set_code, stored_deck, wins, _losses)) = run_info else {
            return Outcome::error(INVALID_PARAMS, "No active Career Limited run");
        };
        let player_deck = if deck_has_cards(&stored_deck) { stored_deck } else { default_limited_deck("G") };
        let opp_name = format!("{set_code} Drafter {}", wins + 1);
        let opp_deck = default_limited_deck(if wins % 2 == 0 { "R" } else { "W" });
        let options = json!({
            "rollbackTurnsAllowed": false,
            "limited": true,
            "aiSkill": 5,
            "career": {
                "user": user,
                "kind": "limited",
                "opponent": format!("limited:{run_id}"),
                "tier": 1,
            },
        });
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
                "warm": [],
            })),
            Err(err) => err,
        }
    }
}

fn deck_has_cards(deck: &Value) -> bool {
    deck.get("cards").and_then(Value::as_array).is_some_and(|a| !a.is_empty())
}

fn deck_has_commanders(deck: &Value) -> bool {
    deck.get("commanders").and_then(Value::as_array).is_some_and(|a| !a.is_empty())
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
            let _ = sqlx::query("UPDATE `career_named_decks` SET `active` = 1 WHERE `id` = ? AND LOWER(`player`) = ?")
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

        // Gauntlet start -> move -> pick -> abandon
        assert!(matches!(
            cm.call(&alice, &req("careerGauntletStart", vec![json!({})]), None).await,
            Outcome::Result(_)
        ));
        let Outcome::Result(moved) = cm.call(&alice, &req("careerGauntletMove", vec![json!("n2")]), None).await else {
            panic!("expected moved");
        };
        assert_eq!(moved["currentNode"], json!("n2"));
        assert!(matches!(cm.call(&alice, &req("careerGauntletAbandon", vec![]), None).await, Outcome::Result(_)));

        // Career Limited start -> coach -> pick
        let Outcome::Result(lim) =
            cm.call(&alice, &req("careerLimitedStart", vec![json!("draft"), json!("FDN")]), None).await
        else {
            panic!("expected limited run");
        };
        assert_eq!(lim["pack"].as_array().unwrap().len(), 15);
        let Outcome::Result(coach) = cm.call(&alice, &req("careerLimitedCoach", vec![]), None).await else {
            panic!("expected coach");
        };
        let pick_idx = coach["recommendedIndex"].as_u64().unwrap();
        let Outcome::Result(after) = cm.call(&alice, &req("careerLimitedPick", vec![json!(pick_idx)]), None).await
        else {
            panic!("expected pick");
        };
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

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn all_13_career_mode_play_rpcs_create_real_lobby_tables_and_emit_host_game() {
        use crate::event::EventManager;
        use crate::session::PushEvent;

        let sessions = SessionManager::in_memory(ServerConfig::default()).await.unwrap();
        let lobby = LobbyManager::in_memory(sessions.clone(), EventManager::new()).await.unwrap();
        let cm = CareerModesManager::in_memory(sessions.clone()).await.unwrap().with_lobby(lobby.clone());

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
        assert!(matches!(
            cm.call(&alice, &req("careerGauntletStart", vec![json!({})]), None).await,
            Outcome::Result(_)
        ));
        assert!(matches!(
            cm.call(&alice, &req("careerLimitedStart", vec![json!("sealed"), json!("FDN")]), None).await,
            Outcome::Result(_)
        ));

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
            assert!(host_ev["data"]["career"].is_object(), "{method} missing career metadata");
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
}
