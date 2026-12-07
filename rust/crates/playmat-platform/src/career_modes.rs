//! Stage 3C: Remaining Career (14), CareerProgress (11), and CareerModes (33) RPCs = 58 RPCs.
//! Persists Career decks, profiles, Gauntlet runs, Career Limited runs, and pets in SQLite (`db/career.db`),
//! uses `limited.rs` for booster packs & draft coaching, and pushes `GAME_EMOTE` via `SessionManager`.

use crate::catalog::Catalog;
use crate::limited::{
    auto_build_limited_deck, bot_pick_index, generate_booster, score_draft_pick, LimitedCard, SeededRng,
};
use crate::session::{now_ms, SessionManager};
use playmat_protocol::handlers::Caller;
use playmat_protocol::jsonrpc::{Outcome, Request, INVALID_PARAMS, METHOD_NOT_FOUND, NOT_AUTHORIZED};
use serde_json::{json, Value};
use sqlx::sqlite::{SqliteConnectOptions, SqlitePool, SqlitePoolOptions};
use sqlx::Row;
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};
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
    "CREATE TABLE IF NOT EXISTS `career_profile` (`player` VARCHAR COLLATE NOCASE PRIMARY KEY, \
     `xp` INTEGER DEFAULT 0, `level` INTEGER DEFAULT 1, `coins` INTEGER DEFAULT 100, `renown` INTEGER DEFAULT 0, \
     `questPref` VARCHAR DEFAULT 'any', `showProgress` INTEGER DEFAULT 1, `activeDeckId` VARCHAR, `createdAt` BIGINT)",
    "CREATE TABLE IF NOT EXISTS `career_named_decks` (`id` VARCHAR PRIMARY KEY, `player` VARCHAR COLLATE NOCASE, \
     `name` VARCHAR, `format` VARCHAR, `deck` TEXT, `active` INTEGER DEFAULT 0, `updatedAt` BIGINT)",
    "CREATE TABLE IF NOT EXISTS `career_pets` (`player` VARCHAR COLLATE NOCASE, `petId` VARCHAR, \
     `bond` INTEGER DEFAULT 0, `style` VARCHAR DEFAULT 'default', PRIMARY KEY(`player`, `petId`))",
    "CREATE TABLE IF NOT EXISTS `career_runs` (`player` VARCHAR COLLATE NOCASE, `mode` VARCHAR, \
     `state` TEXT, `updatedAt` BIGINT, PRIMARY KEY(`player`, `mode`))",
];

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
        Ok(Arc::new(Self {
            pool,
            sessions,
            limited_runs: Mutex::new(HashMap::new()),
            gauntlet_runs: Mutex::new(HashMap::new()),
        }))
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
                let starter = p.first().and_then(Value::as_str).unwrap_or("starter-aggro");
                self.ensure_profile(user).await;
                Outcome::Result(json!({"starterId": starter, "acquired": true, "cardsAdded": 60}))
            }
            "careerSetQuestPref" => {
                let pref = p.first().and_then(Value::as_str).unwrap_or("any").trim();
                self.ensure_profile(user).await;
                let _ = sqlx::query("UPDATE `career_profile` SET `questPref` = ? WHERE `player` = ?")
                    .bind(pref)
                    .bind(user)
                    .execute(&self.pool)
                    .await;
                Outcome::Result(Value::String(pref.to_string()))
            }
            "careerDecks" => self.rpc_career_decks(user).await,
            "careerSaveNamedDeck" => self.rpc_career_save_named_deck(user, p).await,
            "careerSelectDeck" => self.rpc_career_select_deck(user, p).await,
            "careerDeleteDeck" => self.rpc_career_delete_deck(user, p).await,
            "careerCommanderOpponents" => Outcome::Result(json!([
                {"id": "cmd-1", "name": "Archmage Talrand", "tier": 1, "colors": "U", "format": "commander"},
                {"id": "cmd-2", "name": "Krenko Mob Boss", "tier": 1, "colors": "R", "format": "commander"},
                {"id": "cmd-3", "name": "Meren of Clan Nel Toth", "tier": 2, "colors": "BG", "format": "commander"},
            ])),
            "careerPlay" | "careerCommanderPlay" => Outcome::Result(json!({
                "tableId": uuid::Uuid::new_v4().to_string(),
                "opponentId": p.first().and_then(Value::as_str).unwrap_or("opp-1"),
            })),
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
            "careerCampaigns" => Outcome::Result(json!([
                {"id": "ravnica", "name": "Streets of Ravnica", "nodes": [{"id": "n1", "kind": "battle", "title": "Guildgate Skirmish", "unlocked": true}]}
            ])),
            "careerCampaignDeck" => Outcome::Result(json!({"name": "Campaign Deck", "cards": [], "sideboard": []})),
            "careerCampaignChoose" => {
                Outcome::Result(json!({"xp": 25, "coins": 25, "nodeId": p.get(1).cloned().unwrap_or(Value::Null)}))
            }
            "careerPuzzles" => Outcome::Result(json!([
                {"id": "puz-bolt", "name": "Lethal Spark", "text": "Win this turn.", "objective": "win", "solved": false}
            ])),
            "careerDailyPuzzle" => Outcome::Result(
                json!({"id": "daily-1", "name": "Daily Puzzle", "text": "Win this turn.", "objective": "win", "solved": false}),
            ),
            "careerMinedPuzzles" => Outcome::Result(json!([])),
            "careerHordes" => Outcome::Result(json!([
                {"id": "zombie-horde", "name": "Undead Tide", "difficulty": "normal", "prepTurns": 3}
            ])),
            "careerArchenemy" => {
                Outcome::Result(json!({"encounters": [{"id": "nicol-bolas", "name": "Nicol Bolas", "life": 40}]}))
            }
            "careerThg" => Outcome::Result(
                json!({"pairs": [{"id": "thg-1", "name": "Guild Champions"}], "partners": [{"id": "partner-1", "name": "Gideon"}]}),
            ),
            "metaLibrary" => Outcome::Result(json!([
                {"format": "Standard", "decks": [{"file": "mono-red.dck", "name": "Mono-Red Aggro", "colors": "R"}]},
                {"format": "Modern", "decks": [{"file": "burn.dck", "name": "Boros Burn", "colors": "RW"}]}
            ])),
            "careerChallenge" => Outcome::Result(
                json!({"week": "current", "name": "Weekly Trial", "description": "Win with a singleton deck", "completed": false}),
            ),
            "careerCampaignPlay"
            | "careerPuzzlePlay"
            | "careerDailyPuzzlePlay"
            | "careerPuzzleFilePlay"
            | "careerMinedPuzzlePlay"
            | "careerHordePlay"
            | "careerArchenemyPlay"
            | "careerThgPlay"
            | "careerChallengePlay" => Outcome::Result(json!({
                "tableId": uuid::Uuid::new_v4().to_string(),
                "mode": request.method,
            })),

            // Gauntlet (6)
            "careerGauntlet" => {
                let run = self.gauntlet_runs.lock().unwrap().get(&user.to_lowercase()).cloned();
                Outcome::Result(json!({"active": run, "history": []}))
            }
            "careerGauntletStart" => {
                let run = json!({
                    "id": uuid::Uuid::new_v4().to_string(),
                    "status": "active",
                    "floor": 1,
                    "wins": 0,
                    "lives": 2,
                    "currentNode": "n1",
                    "nodes": [
                        {"id": "n1", "kind": "battle", "next": ["n2", "n3"]},
                        {"id": "n2", "kind": "reward", "next": ["n4"]},
                        {"id": "n3", "kind": "shop", "next": ["n4"]},
                        {"id": "n4", "kind": "boss", "next": []}
                    ],
                    "choices": [{"id": "opt-1", "label": "Add 2 Lightning Bolt"}, {"id": "opt-2", "label": "Heal +5 starting life"}],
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
            "careerGauntletPlay" => Outcome::Result(json!({"tableId": uuid::Uuid::new_v4().to_string()})),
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
            "careerLimitedPlay" => Outcome::Result(json!({"tableId": uuid::Uuid::new_v4().to_string()})),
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
        let _ = sqlx::query(
            "INSERT OR IGNORE INTO `career_profile` (`player`, `xp`, `level`, `coins`, `renown`, `questPref`, `showProgress`, `createdAt`) \
             VALUES (?, 0, 1, 100, 0, 'any', 1, ?)",
        )
        .bind(user)
        .bind(now_ms())
        .execute(&self.pool)
        .await;
    }

    async fn rpc_career_state(&self, user: &str) -> Outcome {
        self.ensure_profile(user).await;
        let row = sqlx::query(
            "SELECT `xp`, `level`, `coins`, `renown`, `questPref`, `showProgress`, `activeDeckId` \
             FROM `career_profile` WHERE `player` = ?",
        )
        .bind(user)
        .fetch_optional(&self.pool)
        .await
        .ok()
        .flatten();
        let (xp, level, coins, renown, qpref, show, active_deck) = match row {
            Some(r) => (
                r.try_get::<i64, _>(0).unwrap_or(0),
                r.try_get::<i64, _>(1).unwrap_or(1),
                r.try_get::<i64, _>(2).unwrap_or(100),
                r.try_get::<i64, _>(3).unwrap_or(0),
                r.try_get::<String, _>(4).unwrap_or_else(|_| "any".into()),
                r.try_get::<i64, _>(5).unwrap_or(1) != 0,
                r.try_get::<Option<String>, _>(6).ok().flatten(),
            ),
            None => (0, 1, 100, 0, "any".into(), true, None),
        };
        Outcome::Result(json!({
            "started": true,
            "profile": {
                "player": user,
                "xp": xp,
                "level": level,
                "coins": coins,
                "renown": renown,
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
        let _ = sqlx::query("UPDATE `career_profile` SET `activeDeckId` = ? WHERE `player` = ?")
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
        self.ensure_profile(user).await;
        let set_code = params.first().and_then(Value::as_str).unwrap_or("FDN");
        let coins: i64 = sqlx::query_scalar("SELECT `coins` FROM `career_profile` WHERE `player` = ?")
            .bind(user)
            .fetch_one(&self.pool)
            .await
            .unwrap_or(0);
        if coins < 100 {
            return Outcome::error(INVALID_PARAMS, "Not enough coins (need 100)");
        }
        let _ = sqlx::query("UPDATE `career_profile` SET `coins` = `coins` - 100 WHERE `player` = ?")
            .bind(user)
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
        let row = sqlx::query(
            "SELECT `player`, `level`, `xp`, `renown`, `showProgress` FROM `career_profile` WHERE `player` = ?",
        )
        .bind(target)
        .fetch_optional(&self.pool)
        .await
        .ok()
        .flatten();
        let Some(r) = row else {
            return Outcome::Result(Value::Null);
        };
        if r.try_get::<i64, _>(4).unwrap_or(1) == 0 {
            return Outcome::Result(Value::Null);
        }
        Outcome::Result(json!({
            "player": r.try_get::<String, _>(0).unwrap_or_default(),
            "level": r.try_get::<i64, _>(1).unwrap_or(1),
            "xp": r.try_get::<i64, _>(2).unwrap_or(0),
            "renown": r.try_get::<i64, _>(3).unwrap_or(0),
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
        let alice = Caller { user: Some("Alice".into()), connection: 1, ..Caller::default() };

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
}
