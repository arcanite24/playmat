//! Stage 3C: Home widget layout & activity (3 RPCs), Career League (8 RPCs),
//! and Ranked Ladder with Glicko-2 ratings and seasons (7 RPCs).

use crate::catalog::Catalog;
use crate::limited::{generate_booster, is_basic_land_name, SeededRng};
use crate::lobby::{LobbyManager, SeatLaunch};
use crate::session::{now_ms, SessionManager};
use crate::solo::SoloManager;
use playmat_protocol::handlers::Caller;
use playmat_protocol::jsonrpc::{Outcome, Request, INTERNAL_ERROR, INVALID_PARAMS, METHOD_NOT_FOUND, NOT_AUTHORIZED};
use serde_json::{json, Value};
use sqlx::sqlite::{SqliteConnectOptions, SqlitePool, SqlitePoolOptions};
use sqlx::Row;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::{Arc, RwLock};
use std::time::Duration;

pub const METHODS: &[&str] = &[
    // Home (3)
    "homeLayoutGet",
    "homeLayoutSet",
    "homeActivity",
    // League (8)
    "leagueState",
    "leagueStart",
    "leagueSets",
    "leagueOpen",
    "leagueDecks",
    "leagueSaveDeck",
    "leagueCraftMissing",
    "leagueDeleteDeck",
    // Ladder (7)
    "ladderState",
    "ladderOpponent",
    "ladderPlay",
    "leaguePlay",
    "ladderResult",
    "ladderGameDeck",
    "ladderMythicStandings",
];

const HOME_LAYOUT_KEY: &str = "home.layout";
const HOME_MAX_JSON: usize = 8192;
const HOME_MAX_WIDGETS: usize = 24;
const DAY_MS: i64 = 24 * 60 * 60 * 1000;
const RANKS: [&str; 6] = ["bronze", "silver", "gold", "platinum", "diamond", "mythic"];
const PIPS_PER_TIER: i64 = 4;
const RANK_STEPS: i64 = 4 * PIPS_PER_TIER;
const MYTHIC_STEP: i64 = 5 * RANK_STEPS;
const DEFAULT_SEASON_START: (i64, u32, u32) = (2026, 11, 1);
const DEFAULT_SEASON_MONTHS: i64 = 2;

const LADDER_SCHEMA: &[&str] = &[
    "CREATE TABLE IF NOT EXISTS `ladder_standing` (`user` TEXT NOT NULL, `format` TEXT NOT NULL, `queue` TEXT NOT NULL, \
     `season` INTEGER NOT NULL, `step` INTEGER NOT NULL, `peak` INTEGER NOT NULL, `streak` INTEGER NOT NULL, \
     `won` INTEGER NOT NULL, `lost` INTEGER NOT NULL, `drew` INTEGER NOT NULL, `updated` INTEGER NOT NULL, \
     PRIMARY KEY (`user`, `format`, `queue`, `season`))",
    "CREATE TABLE IF NOT EXISTS `ladder_rating` (`subject` TEXT NOT NULL, `format` TEXT NOT NULL, `queue` TEXT NOT NULL, \
     `rating` REAL NOT NULL, `rd` REAL NOT NULL, `volatility` REAL NOT NULL, `games` INTEGER NOT NULL, \
     `updated` INTEGER NOT NULL, PRIMARY KEY (`subject`, `format`, `queue`))",
    "CREATE TABLE IF NOT EXISTS `ladder_games` (`id` TEXT PRIMARY KEY, `user` TEXT NOT NULL, `format` TEXT NOT NULL, \
     `queue` TEXT NOT NULL, `season` INTEGER NOT NULL, `bot` TEXT NOT NULL, `deck` TEXT, `status` TEXT NOT NULL, \
     `started` INTEGER NOT NULL, `ended` INTEGER, `step_before` INTEGER, `step_after` INTEGER, \
     `rating_before` REAL, `rating_after` REAL, `engine` TEXT, `bot_deck` TEXT, `bot_archetype` TEXT, \
     `turns` INTEGER, `game_score` TEXT)",
    "CREATE TABLE IF NOT EXISTS `ladder_rewards` (`user` TEXT NOT NULL, `format` TEXT NOT NULL, `queue` TEXT NOT NULL, \
     `season` INTEGER NOT NULL, `rank` TEXT NOT NULL, `paid` INTEGER NOT NULL, \
     PRIMARY KEY (`user`, `format`, `queue`, `season`, `rank`))",
    "CREATE TABLE IF NOT EXISTS `ladder_picks` (`user` TEXT NOT NULL, `format` TEXT NOT NULL, `queue` TEXT NOT NULL, \
     `bot_id` TEXT NOT NULL, `picked_at` INTEGER NOT NULL, PRIMARY KEY (`user`, `format`, `queue`))",
    "CREATE TABLE IF NOT EXISTS `league` (`user` TEXT NOT NULL, `format` TEXT NOT NULL, `started` INTEGER NOT NULL, \
     `starters` TEXT NOT NULL, PRIMARY KEY (`user`, `format`))",
    "CREATE TABLE IF NOT EXISTS `league_tokens` (`user` TEXT NOT NULL, `format` TEXT NOT NULL, \
     `tokens` INTEGER NOT NULL DEFAULT 0, PRIMARY KEY (`user`, `format`))",
    "CREATE TABLE IF NOT EXISTS `league_decks` (`user` TEXT NOT NULL, `id` TEXT NOT NULL, `name` TEXT NOT NULL, \
     `format` TEXT NOT NULL, `deck` TEXT NOT NULL, `updated` INTEGER NOT NULL, PRIMARY KEY (`user`, `id`))",
];

const LEAGUE_TABLES_SQL: &[&str] = &[
    "CREATE TABLE IF NOT EXISTS `league` (`user` TEXT NOT NULL, `format` TEXT NOT NULL, `started` INTEGER NOT NULL, \
     `starters` TEXT NOT NULL, PRIMARY KEY (`user`, `format`))",
    "CREATE TABLE IF NOT EXISTS `league_tokens` (`user` TEXT NOT NULL, `format` TEXT NOT NULL, \
     `tokens` INTEGER NOT NULL DEFAULT 0, PRIMARY KEY (`user`, `format`))",
    "CREATE TABLE IF NOT EXISTS `league_decks` (`user` TEXT NOT NULL, `id` TEXT NOT NULL, `name` TEXT NOT NULL, \
     `format` TEXT NOT NULL, `deck` TEXT NOT NULL, `updated` INTEGER NOT NULL, PRIMARY KEY (`user`, `id`))",
];

pub struct LadderManager {
    pool: SqlitePool,
    #[allow(dead_code)]
    sessions: Arc<SessionManager>,
    lobby: Arc<LobbyManager>,
    solo: Arc<SoloManager>,
    career_pool: RwLock<Option<SqlitePool>>,
}

impl LadderManager {
    pub async fn open(
        db_path: Option<&Path>,
        sessions: Arc<SessionManager>,
        lobby: Arc<LobbyManager>,
        solo: Arc<SoloManager>,
    ) -> anyhow::Result<Arc<Self>> {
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
        for s in LADDER_SCHEMA {
            sqlx::query(s).execute(&pool).await?;
        }
        Ok(Arc::new(Self { pool, sessions, lobby, solo, career_pool: RwLock::new(None) }))
    }

    /// Attaches the shared `career.db` pool so League RPCs read and spend real `profile` balances and Java League tables.
    pub fn set_career(&self, pool: SqlitePool) {
        *self.career_pool.write().unwrap() = Some(pool);
    }

    fn league_pool(&self) -> SqlitePool {
        self.career_pool.read().unwrap().clone().unwrap_or_else(|| self.pool.clone())
    }

    async fn ensure_league_tables(&self, pool: &SqlitePool) {
        for q in LEAGUE_TABLES_SQL {
            let _ = sqlx::query(q).execute(pool).await;
        }
    }

    async fn active_season(&self, now: i64) -> i64 {
        let cal = calendar_season(now);
        let max_db: i64 = sqlx::query_scalar("SELECT COALESCE(MAX(`season`), 0) FROM `ladder_standing`")
            .fetch_optional(&self.pool)
            .await
            .ok()
            .flatten()
            .unwrap_or(0);
        cal.max(max_db)
    }

    pub fn with_career(self: Arc<Self>, pool: SqlitePool) -> Arc<Self> {
        self.set_career(pool);
        self
    }

    pub async fn in_memory(
        sessions: Arc<SessionManager>,
        lobby: Arc<LobbyManager>,
        solo: Arc<SoloManager>,
    ) -> anyhow::Result<Arc<Self>> {
        Self::open(None, sessions, lobby, solo).await
    }

    pub fn handles(&self, method: &str) -> bool {
        METHODS.contains(&method)
    }

    pub async fn call(&self, caller: &Caller, request: &Request, catalog: Option<&Catalog>) -> Outcome {
        let p = &request.params;
        match request.method.as_str() {
            // Home (3)
            "homeLayoutGet" => self.rpc_home_layout_get(caller).await,
            "homeLayoutSet" => self.rpc_home_layout_set(caller, p).await,
            "homeActivity" => self.rpc_home_activity(caller, p).await,
            // League (8)
            "leagueState" => self.rpc_league_state(caller).await,
            "leagueStart" => self.rpc_league_start(caller, p).await,
            "leagueSets" => self.rpc_league_sets(caller, p, catalog).await,
            "leagueOpen" => self.rpc_league_open(caller, p, catalog).await,
            "leagueDecks" => self.rpc_league_decks(caller, p).await,
            "leagueSaveDeck" => self.rpc_league_save_deck(caller, p).await,
            "leagueCraftMissing" => self.rpc_league_craft_missing(caller, p, catalog).await,
            "leagueDeleteDeck" => self.rpc_league_delete_deck(caller, p).await,
            // Ladder (7)
            "ladderState" => self.rpc_ladder_state(caller, p).await,
            "ladderOpponent" => self.rpc_ladder_opponent(caller, p),
            "ladderPlay" => self.rpc_ladder_play(caller, p, "open").await,
            "leaguePlay" => self.rpc_ladder_play(caller, p, "league").await,
            "ladderResult" => self.rpc_ladder_result(caller, p).await,
            "ladderGameDeck" => self.rpc_ladder_game_deck(caller, p).await,
            "ladderMythicStandings" => self.rpc_ladder_mythic_standings(caller, p).await,
            _ => Outcome::error(METHOD_NOT_FOUND, "Unknown home/league/ladder method"),
        }
    }

    // -------------------------------------------------------------------------
    // Home (3)
    // -------------------------------------------------------------------------

    async fn rpc_home_layout_get(&self, caller: &Caller) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        match self.solo.get_state(user, HOME_LAYOUT_KEY).await {
            Some(s) => Outcome::Result(Value::String(s)),
            None => Outcome::Result(Value::Null),
        }
    }

    async fn rpc_home_layout_set(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let raw = params.first().and_then(Value::as_str).unwrap_or("");
        if raw.is_empty() || raw.len() > HOME_MAX_JSON {
            return Outcome::error(INVALID_PARAMS, "That isn't a Home layout.");
        }
        let Ok(val) = serde_json::from_str::<Value>(raw) else {
            return Outcome::error(INVALID_PARAMS, "That isn't a Home layout.");
        };
        if val.get("v").and_then(Value::as_i64) != Some(1) {
            return Outcome::error(INVALID_PARAMS, "That isn't a Home layout.");
        }
        let Some(items) = val.get("items").and_then(Value::as_array) else {
            return Outcome::error(INVALID_PARAMS, "That isn't a Home layout.");
        };
        if items.len() > HOME_MAX_WIDGETS {
            return Outcome::error(INVALID_PARAMS, format!("Home holds at most {HOME_MAX_WIDGETS} widgets."));
        }
        let mut seen = HashSet::new();
        for item in items {
            let key = item.get("key").and_then(Value::as_str).unwrap_or("");
            let id = item.get("id").and_then(Value::as_str).unwrap_or("");
            if key.is_empty() || id.is_empty() || !seen.insert(key.to_string()) {
                return Outcome::error(INVALID_PARAMS, "Every widget needs its own key and id.");
            }
        }
        let clean = val.to_string();
        self.solo.set_state(user, HOME_LAYOUT_KEY, &clean).await;
        Outcome::Result(Value::String(clean))
    }

    async fn rpc_home_activity(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let offset_min = params.first().and_then(Value::as_i64).unwrap_or(0);
        if offset_min.abs() > 14 * 60 {
            return Outcome::error(INVALID_PARAMS, "offsetMinutes is out of range");
        }
        let now = now_ms();
        let offset_ms = offset_min * 60_000;
        let today = (now + offset_ms).div_euclid(DAY_MS);
        let since = (today - 13) * DAY_MS - offset_ms;
        let rows = sqlx::query(
            "SELECT `ended`, `status`, `bot`, `queue` FROM `ladder_games` \
             WHERE `user` = ? AND `ended` >= ? ORDER BY `ended` DESC LIMIT 200",
        )
        .bind(user.to_lowercase())
        .bind(since)
        .fetch_all(&self.pool)
        .await
        .unwrap_or_default();

        let mut days = vec![0i64; 14];
        let mut games = Vec::new();
        for r in &rows {
            let at: i64 = r.try_get(0).unwrap_or(0);
            let st: String = r.try_get(1).unwrap_or_default();
            let opp: String = r.try_get(2).unwrap_or_default();
            let idx = (at + offset_ms).div_euclid(DAY_MS) - (today - 13);
            if (0..14).contains(&idx) {
                days[idx as usize] += 1;
            }
            if games.len() < 8 {
                let won = match st.as_str() {
                    "won" => Value::Bool(true),
                    "lost" => Value::Bool(false),
                    _ => Value::Null,
                };
                games.push(json!({"at": at, "won": won, "opponent": opp, "career": true}));
            }
        }
        let mut streak = 0i64;
        let start = if days[13] > 0 { 13 } else { 12 };
        for i in (0..=start).rev() {
            if days[i] > 0 {
                streak += 1;
            } else {
                break;
            }
        }
        Outcome::Result(json!({"days": days, "streak": streak, "games": games}))
    }

    // -------------------------------------------------------------------------
    // League (8)
    // -------------------------------------------------------------------------

    async fn read_career_balances(&self, user: &str) -> (i64, i64, i64, i64, i64, i64) {
        let pool = self.career_pool.read().unwrap().clone();
        let Some(pool) = pool else {
            return (0, 0, 0, 0, 0, 0);
        };
        let key = user.to_lowercase();
        let row = sqlx::query(
            "SELECT `coins`, `wc_common`, `wc_uncommon`, `wc_rare`, `wc_mythic`, `pack_tokens` \
             FROM `profile` WHERE `user` = ?",
        )
        .bind(&key)
        .fetch_optional(&pool)
        .await
        .ok()
        .flatten();
        match row {
            Some(r) => (
                r.try_get::<i64, _>(0).unwrap_or(0),
                r.try_get::<i64, _>(1).unwrap_or(0),
                r.try_get::<i64, _>(2).unwrap_or(0),
                r.try_get::<i64, _>(3).unwrap_or(0),
                r.try_get::<i64, _>(4).unwrap_or(0),
                r.try_get::<i64, _>(5).unwrap_or(0),
            ),
            None => (0, 0, 0, 0, 0, 0),
        }
    }

    async fn rpc_league_state(&self, caller: &Caller) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let key = user.to_lowercase();
        let lpool = self.league_pool();
        self.ensure_league_tables(&lpool).await;
        let formats = ["standard", "pioneer", "modern", "pauper", "commander", "brawl", "legacy"];
        let started_rows = sqlx::query("SELECT `format` FROM `league` WHERE `user` = ?")
            .bind(&key)
            .fetch_all(&lpool)
            .await
            .unwrap_or_default();
        let mut started_set: HashSet<String> = HashSet::new();
        for r in started_rows {
            started_set.insert(r.try_get::<String, _>(0).unwrap_or_default());
        }
        let token_rows = sqlx::query("SELECT `format`, `tokens` FROM `league_tokens` WHERE `user` = ?")
            .bind(&key)
            .fetch_all(&lpool)
            .await
            .unwrap_or_default();
        let mut tokens_map: HashMap<String, i64> = HashMap::new();
        for r in token_rows {
            tokens_map.insert(r.try_get::<String, _>(0).unwrap_or_default(), r.try_get::<i64, _>(1).unwrap_or(0));
        }
        let decks = self.list_league_decks(user, None).await;
        let format_views: Vec<Value> = formats
            .iter()
            .map(|f| {
                let is_started = started_set.contains(*f);
                let toks = tokens_map.get(*f).copied().unwrap_or(0);
                let f_decks: Vec<Value> = decks.iter().filter(|d| d["format"].as_str() == Some(*f)).cloned().collect();
                json!({
                    "format": f,
                    "started": is_started,
                    "tokens": toks,
                    "packTokens": toks,
                    "decks": f_decks.len(),
                    "starters": default_league_starters(f),
                    "starterCount": if *f == "commander" { 1 } else { 2 },
                    "startPacks": 6,
                    "mixed": *f == "pioneer",
                })
            })
            .collect();
        let (coins, wc_common, wc_uncommon, wc_rare, wc_mythic, pack_tokens) = self.read_career_balances(user).await;
        Outcome::Result(json!({
            "formats": format_views,
            "first": started_set.is_empty(),
            "coins": coins,
            "packTokens": pack_tokens,
            "packPrice": 100,
            "wildcards": {
                "common": wc_common,
                "uncommon": wc_uncommon,
                "rare": wc_rare,
                "mythic": wc_mythic,
            },
        }))
    }

    async fn rpc_league_start(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let key = user.to_lowercase();
        let lpool = self.league_pool();
        self.ensure_league_tables(&lpool).await;
        let format = params.first().and_then(Value::as_str).unwrap_or("standard").trim().to_lowercase();
        let starters: Vec<String> = params
            .get(1)
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect())
            .unwrap_or_default();
        if starters.is_empty() {
            return Outcome::error(INVALID_PARAMS, "Choose at least one starter");
        }
        let now = now_ms();
        let _ = sqlx::query(
            "INSERT OR REPLACE INTO `league` (`user`, `format`, `started`, `starters`) VALUES (?, ?, ?, ?)",
        )
        .bind(&key)
        .bind(&format)
        .bind(now)
        .bind(starters.join(","))
        .execute(&lpool)
        .await;
        let _ = sqlx::query(
            "INSERT INTO `league_tokens` (`user`, `format`, `tokens`) VALUES (?, ?, 6) \
             ON CONFLICT(`user`, `format`) DO UPDATE SET `tokens` = MAX(`tokens`, 6)",
        )
        .bind(&key)
        .bind(&format)
        .execute(&lpool)
        .await;
        let mut created_decks = Vec::new();
        for s in &starters {
            let id = uuid::Uuid::new_v4().to_string();
            let deck = json!({"name": s, "cards": [], "sideboard": []});
            let _ = sqlx::query(
                "INSERT INTO `league_decks` (`user`, `id`, `name`, `format`, `deck`, `updated`) \
                 VALUES (?, ?, ?, ?, ?, ?)",
            )
            .bind(&key)
            .bind(&id)
            .bind(s)
            .bind(&format)
            .bind(deck.to_string())
            .bind(now)
            .execute(&lpool)
            .await;
            created_decks
                .push(json!({"id": id, "name": s, "format": format, "valid": true, "missing": [], "errors": []}));
        }
        Outcome::Result(json!({
            "format": format,
            "packTokens": 6,
            "decks": created_decks,
            "wildcardsGranted": {"common": 4, "uncommon": 4, "rare": 2, "mythic": 1},
        }))
    }

    async fn rpc_league_sets(&self, caller: &Caller, params: &[Value], catalog: Option<&Catalog>) -> Outcome {
        if caller.user.is_none() {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        }
        let format = params.first().and_then(Value::as_str).unwrap_or("standard").to_lowercase();
        let mut priority = Vec::new();
        let mut sets = Vec::new();
        if let Some(cat) = catalog {
            let eternal_commander = format == "commander";
            for s in cat.shop_sets(now_ms()).await {
                let mut item = json!({
                    "setCode": s.set_code,
                    "code": s.set_code,
                    "name": s.name,
                    "releaseDate": s.release_date_str,
                });
                if let Some(c) = s.cover {
                    item["cover"] = c;
                }
                if eternal_commander && (s.category == "commander" || s.category == "masters") {
                    priority.push(item);
                } else {
                    sets.push(item);
                }
            }
        }
        priority.extend(sets);
        if priority.is_empty() {
            priority.push(json!({"setCode": "FDN", "code": "FDN", "name": "Foundations", "releaseDate": "2024-11-15"}));
        }
        Outcome::Result(Value::Array(priority))
    }

    async fn rpc_league_open(&self, caller: &Caller, params: &[Value], catalog: Option<&Catalog>) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let key = user.to_lowercase();
        let lpool = self.league_pool();
        self.ensure_league_tables(&lpool).await;
        let format = params.first().and_then(Value::as_str).unwrap_or("standard").to_lowercase();
        let set_code = params.get(1).and_then(Value::as_str).unwrap_or("FDN");
        let _ =
            sqlx::query("UPDATE `league_tokens` SET `tokens` = MAX(0, `tokens` - 1) WHERE `user` = ? AND `format` = ?")
                .bind(&key)
                .bind(&format)
                .execute(&lpool)
                .await;
        let mut cards_json = Vec::new();
        if let Some(cat) = catalog {
            if let Ok((info, pool)) = cat.booster_pool(set_code).await {
                let mut rng = SeededRng::new(now_ms() as u64);
                let pack = generate_booster(&info, &pool, &mut rng);
                for c in pack {
                    cards_json.push(json!({
                        "name": c.name,
                        "setCode": c.set_code,
                        "cardNumber": c.card_number,
                        "rarity": c.rarity,
                    }));
                }
            }
        }
        Outcome::Result(json!({
            "format": format,
            "setCode": set_code,
            "cards": cards_json,
            "paidWith": "leagueToken",
        }))
    }

    async fn rpc_league_decks(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let format = params.first().and_then(Value::as_str).filter(|s| !s.is_empty());
        Outcome::Result(Value::Array(self.list_league_decks(user, format).await))
    }

    async fn rpc_league_save_deck(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let key = user.to_lowercase();
        let lpool = self.league_pool();
        self.ensure_league_tables(&lpool).await;
        let id = params
            .first()
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
        let name = params.get(1).and_then(Value::as_str).unwrap_or("League Deck").trim();
        let format = params.get(2).and_then(Value::as_str).unwrap_or("standard").trim().to_lowercase();
        let deck = params.get(3).cloned().unwrap_or_else(|| json!({"cards": [], "sideboard": []}));
        let now = now_ms();
        let _ = sqlx::query(
            "INSERT OR REPLACE INTO `league_decks` (`user`, `id`, `name`, `format`, `deck`, `updated`) \
             VALUES (?, ?, ?, ?, ?, ?)",
        )
        .bind(&key)
        .bind(&id)
        .bind(name)
        .bind(&format)
        .bind(deck.to_string())
        .bind(now)
        .execute(&lpool)
        .await;
        Outcome::Result(json!({
            "id": id,
            "name": name,
            "format": format,
            "deck": deck,
            "valid": true,
            "missing": [],
            "errors": [],
            "updated": now,
            "updatedAt": now,
        }))
    }

    async fn rpc_league_craft_missing(&self, caller: &Caller, params: &[Value], catalog: Option<&Catalog>) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let key = user.to_lowercase();
        let lpool = self.league_pool();
        self.ensure_league_tables(&lpool).await;
        let id = params.first().and_then(Value::as_str).unwrap_or("");
        let row = sqlx::query(
            "SELECT `id`, `name`, `format`, `deck`, `updated` FROM `league_decks` WHERE `id` = ? AND `user` = ?",
        )
        .bind(id)
        .bind(&key)
        .fetch_optional(&lpool)
        .await
        .ok()
        .flatten();
        let Some(r) = row else {
            return Outcome::error(INVALID_PARAMS, "League deck not found");
        };
        let deck_id: String = r.try_get(0).unwrap_or_default();
        let deck_name: String = r.try_get(1).unwrap_or_default();
        let format: String = r.try_get(2).unwrap_or_default();
        let deck_raw: String = r.try_get(3).unwrap_or_else(|_| "{}".into());
        let updated_at: i64 = r.try_get(4).unwrap_or(0);
        let deck_val: Value = serde_json::from_str::<Value>(&deck_raw).unwrap_or_else(|_| json!({}));

        let career_pool = self.career_pool.read().unwrap().clone();
        let mut crafted_total = 0i64;
        if let Some(pool) = career_pool {
            let _ = sqlx::query(
                "CREATE TABLE IF NOT EXISTS `cards` (`user` TEXT NOT NULL, `set_code` TEXT NOT NULL, \
                 `card_number` TEXT NOT NULL, `name` TEXT NOT NULL, `rarity` TEXT NOT NULL, \
                 `count` INTEGER NOT NULL, PRIMARY KEY (`user`, `set_code`, `card_number`))",
            )
            .execute(&pool)
            .await;
            let owned_rows =
                sqlx::query("SELECT LOWER(`name`), SUM(`count`) FROM `cards` WHERE `user` = ? GROUP BY LOWER(`name`)")
                    .bind(&key)
                    .fetch_all(&pool)
                    .await
                    .unwrap_or_default();
            let mut owned: HashMap<String, i64> = HashMap::new();
            for orow in owned_rows {
                let cname: String = orow.try_get(0).unwrap_or_default();
                let cnt: i64 = orow.try_get(1).unwrap_or(0);
                owned.insert(cname, cnt);
            }

            let wanted = collect_deck_card_needs(&deck_val);
            let mut missing: Vec<(String, String, String, String, i64)> = Vec::new();
            for (name, (qty, set_code, card_number, raw_rarity)) in wanted {
                if is_basic_land_name(&name) {
                    continue;
                }
                let have = owned.get(&name.to_lowercase()).copied().unwrap_or(0);
                let need = (qty - have).max(0);
                if need > 0 {
                    let rarity = normalize_rarity(&raw_rarity, &name, catalog, &set_code, &card_number).await;
                    let sc = if set_code.is_empty() { "FDN".into() } else { set_code };
                    let cn = if card_number.is_empty() { name.clone() } else { card_number };
                    missing.push((name, sc, cn, rarity, need));
                }
            }

            if !missing.is_empty() {
                let (coins, wc_common, wc_uncommon, wc_rare, wc_mythic, _) = self.read_career_balances(user).await;
                let mut need_c = 0i64;
                let mut need_u = 0i64;
                let mut need_r = 0i64;
                let mut need_m = 0i64;
                for (_, _, _, rarity, count) in &missing {
                    match rarity.as_str() {
                        "mythic" => need_m += *count,
                        "rare" => need_r += *count,
                        "uncommon" => need_u += *count,
                        "land" => {}
                        _ => need_c += *count,
                    }
                }
                let spend_c = need_c.min(wc_common);
                let spend_u = need_u.min(wc_uncommon);
                let coin_cost = (need_c - spend_c) * 25 + (need_u - spend_u) * 50;
                let mut shortages = Vec::new();
                if need_m > wc_mythic {
                    shortages.push(format!("{need_m} mythic wildcards (you have {wc_mythic})"));
                }
                if need_r > wc_rare {
                    shortages.push(format!("{need_r} rare wildcards (you have {wc_rare})"));
                }
                if coin_cost > coins {
                    shortages.push(format!("{coin_cost} coins (you have {coins})"));
                }
                if !shortages.is_empty() {
                    return Outcome::error(
                        INVALID_PARAMS,
                        format!("Crafting the missing cards takes {}.", shortages.join(", ")),
                    );
                }

                let Ok(mut tx) = pool.begin().await else {
                    return Outcome::error(INTERNAL_ERROR, "Could not start crafting transaction");
                };
                let debit = sqlx::query(
                    "UPDATE `profile` SET `coins` = `coins` - ?, `wc_common` = `wc_common` - ?, \
                     `wc_uncommon` = `wc_uncommon` - ?, `wc_rare` = `wc_rare` - ?, `wc_mythic` = `wc_mythic` - ? \
                     WHERE `user` = ? AND `coins` >= ? AND `wc_common` >= ? AND `wc_uncommon` >= ? \
                     AND `wc_rare` >= ? AND `wc_mythic` >= ?",
                )
                .bind(coin_cost)
                .bind(spend_c)
                .bind(spend_u)
                .bind(need_r)
                .bind(need_m)
                .bind(&key)
                .bind(coin_cost)
                .bind(spend_c)
                .bind(spend_u)
                .bind(need_r)
                .bind(need_m)
                .execute(&mut *tx)
                .await;
                let Ok(res) = debit else {
                    let _ = tx.rollback().await;
                    return Outcome::error(INTERNAL_ERROR, "Could not deduct crafting balances");
                };
                if res.rows_affected() != 1 {
                    let _ = tx.rollback().await;
                    return Outcome::error(INVALID_PARAMS, "Insufficient coins or wildcards to craft missing cards.");
                }

                for (name, sc, cn, rarity, count) in &missing {
                    let inserted = sqlx::query(
                        "INSERT INTO `cards` (`user`, `set_code`, `card_number`, `name`, `rarity`, `count`) \
                         VALUES (?, ?, ?, ?, ?, ?) \
                         ON CONFLICT(`user`, `set_code`, `card_number`) DO UPDATE SET `count` = `count` + excluded.`count`",
                    )
                    .bind(&key)
                    .bind(sc)
                    .bind(cn)
                    .bind(name)
                    .bind(rarity)
                    .bind(*count)
                    .execute(&mut *tx)
                    .await;
                    if inserted.is_err() {
                        let _ = tx.rollback().await;
                        return Outcome::error(INTERNAL_ERROR, "Could not store crafted cards");
                    }
                    crafted_total += *count;
                }
                if tx.commit().await.is_err() {
                    return Outcome::error(INTERNAL_ERROR, "Could not commit crafted cards");
                }
            }
        }

        let (coins, wc_common, wc_uncommon, wc_rare, wc_mythic, _) = self.read_career_balances(user).await;
        Outcome::Result(json!({
            "id": deck_id,
            "name": deck_name,
            "format": format,
            "deck": deck_val,
            "valid": true,
            "missing": [],
            "errors": [],
            "crafted": crafted_total,
            "coins": coins,
            "wildcards": {
                "common": wc_common,
                "uncommon": wc_uncommon,
                "rare": wc_rare,
                "mythic": wc_mythic,
            },
            "updated": updated_at,
            "updatedAt": updated_at,
        }))
    }

    async fn rpc_league_delete_deck(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let key = user.to_lowercase();
        let lpool = self.league_pool();
        self.ensure_league_tables(&lpool).await;
        let id = params.first().and_then(Value::as_str).unwrap_or("");
        let deleted = sqlx::query("DELETE FROM `league_decks` WHERE `id` = ? AND `user` = ?")
            .bind(id)
            .bind(&key)
            .execute(&lpool)
            .await
            .map(|r| r.rows_affected() > 0)
            .unwrap_or(false);
        Outcome::Result(Value::Bool(deleted))
    }

    async fn list_league_decks(&self, user: &str, format: Option<&str>) -> Vec<Value> {
        let key = user.to_lowercase();
        let lpool = self.league_pool();
        self.ensure_league_tables(&lpool).await;
        let rows = if let Some(f) = format {
            sqlx::query(
                "SELECT `id`, `name`, `format`, `deck`, `updated` FROM `league_decks` \
                 WHERE `user` = ? AND `format` = ? ORDER BY `updated` DESC",
            )
            .bind(&key)
            .bind(f.to_lowercase())
            .fetch_all(&lpool)
            .await
            .unwrap_or_default()
        } else {
            sqlx::query(
                "SELECT `id`, `name`, `format`, `deck`, `updated` FROM `league_decks` \
                 WHERE `user` = ? ORDER BY `updated` DESC",
            )
            .bind(&key)
            .fetch_all(&lpool)
            .await
            .unwrap_or_default()
        };
        rows.iter()
            .map(|r| {
                let deck_raw: String = r.try_get(3).unwrap_or_else(|_| "{}".into());
                let upd: i64 = r.try_get(4).unwrap_or(0);
                json!({
                    "id": r.try_get::<String, _>(0).unwrap_or_default(),
                    "name": r.try_get::<String, _>(1).unwrap_or_default(),
                    "format": r.try_get::<String, _>(2).unwrap_or_default(),
                    "deck": serde_json::from_str::<Value>(&deck_raw).unwrap_or_else(|_| json!({})),
                    "valid": true,
                    "missing": [],
                    "errors": [],
                    "updated": upd,
                    "updatedAt": upd,
                })
            })
            .collect()
    }

    // -------------------------------------------------------------------------
    // Ladder (7) + Glicko-2
    // -------------------------------------------------------------------------

    async fn rpc_ladder_state(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let key = user.to_lowercase();
        let format = params.first().and_then(Value::as_str).unwrap_or("standard").to_lowercase();
        let queue = params.get(1).and_then(Value::as_str).unwrap_or("open").to_lowercase();
        let now = now_ms();
        let season = self.active_season(now).await;
        let row = sqlx::query(
            "SELECT `step`, `peak`, `streak`, `won`, `lost`, `drew` \
             FROM `ladder_standing` WHERE `user` = ? AND `format` = ? AND `queue` = ? AND `season` = ?",
        )
        .bind(&key)
        .bind(&format)
        .bind(&queue)
        .bind(season)
        .fetch_optional(&self.pool)
        .await
        .ok()
        .flatten();
        let (step, peak_step, streak, won, lost, drew) = match row {
            Some(r) => (
                r.try_get::<i64, _>(0).unwrap_or(0),
                r.try_get::<i64, _>(1).unwrap_or(0),
                r.try_get::<i64, _>(2).unwrap_or(0),
                r.try_get::<i64, _>(3).unwrap_or(0),
                r.try_get::<i64, _>(4).unwrap_or(0),
                r.try_get::<i64, _>(5).unwrap_or(0),
            ),
            None => (0, 0, 0, 0, 0, 0),
        };
        let rating: f64 = if step >= MYTHIC_STEP && format != "limited" {
            let subj = format!("user:{key}");
            sqlx::query_scalar(
                "SELECT `rating` FROM `ladder_rating` WHERE `subject` = ? AND `format` = ? AND `queue` = ?",
            )
            .bind(&subj)
            .bind(&format)
            .bind(&queue)
            .fetch_optional(&self.pool)
            .await
            .ok()
            .flatten()
            .unwrap_or(1500.0)
        } else {
            1500.0
        };
        let (rank, tier, pips, label) = rank_info(step);
        let (_, _, _, peak_label) = rank_info(peak_step);
        let season_ends = season_ends_ms(season.max(calendar_season(now)));
        let days_left = ((season_ends - now + DAY_MS - 1) / DAY_MS).max(1);

        // Past seasons
        let past_rows = sqlx::query(
            "SELECT `season`, `step`, `peak` FROM `ladder_standing` \
             WHERE `user` = ? AND `format` = ? AND `queue` = ? AND `season` < ? ORDER BY `season` DESC",
        )
        .bind(&key)
        .bind(&format)
        .bind(&queue)
        .bind(season)
        .fetch_all(&self.pool)
        .await
        .unwrap_or_default();
        let mut seasons_view = Vec::with_capacity(past_rows.len());
        for (idx, pr) in past_rows.iter().enumerate() {
            let p_season: i64 = pr.try_get(0).unwrap_or(0);
            let p_step: i64 = pr.try_get(1).unwrap_or(0);
            let p_peak: i64 = pr.try_get(2).unwrap_or(0);
            let mut obj = json!({
                "season": p_season,
                "seasonName": format!("Season {}", p_season + 1),
                "peakStep": p_peak,
                "peakRank": rank_info(p_peak).0,
                "peakLabel": rank_info(p_peak).3,
                "endLabel": rank_info(p_step).3,
            });
            if idx == 0 {
                obj["placedLabel"] = json!(rank_info(placement_after_reset(p_step)).3);
            }
            seasons_view.push(obj);
        }
        let last_season = seasons_view.first().cloned().unwrap_or(Value::Null);

        // Recent games
        let recent_rows = sqlx::query(
            "SELECT `id`, `status`, `bot`, `deck`, `bot_archetype`, `step_before`, `step_after`, \
             `turns`, `game_score`, `started`, `ended`, `bot_deck` \
             FROM `ladder_games` WHERE `user` = ? AND `format` = ? AND `queue` = ? ORDER BY `started` DESC LIMIT 10",
        )
        .bind(&key)
        .bind(&format)
        .bind(&queue)
        .fetch_all(&self.pool)
        .await
        .unwrap_or_default();
        let recent: Vec<Value> = recent_rows
            .iter()
            .map(|gr| {
                let id: String = gr.try_get(0).unwrap_or_default();
                let st: String = gr.try_get(1).unwrap_or_default();
                let bot_id: String = gr.try_get(2).unwrap_or_default();
                let deck: Option<String> = gr.try_get(3).ok().flatten();
                let arch: Option<String> = gr.try_get(4).ok().flatten();
                let sb: Option<i64> = gr.try_get(5).ok().flatten();
                let sa: Option<i64> = gr.try_get(6).ok().flatten();
                let turns: Option<i64> = gr.try_get(7).ok().flatten();
                let game_score: Option<String> = gr.try_get(8).ok().flatten();
                let started: i64 = gr.try_get(9).unwrap_or(0);
                let ended: Option<i64> = gr.try_get(10).ok().flatten();
                let bot_deck: Option<String> = gr.try_get(11).ok().flatten();
                let delta = match (sb, sa) {
                    (Some(b), Some(a)) => Some(a - b),
                    _ => None,
                };
                let opp_name = display_bot_name(&bot_id);
                json!({
                    "id": id,
                    "status": st,
                    "opponent": {
                        "botId": bot_id,
                        "name": opp_name,
                        "archetype": arch.clone().unwrap_or_else(|| "midrange".into()),
                    },
                    "deck": deck,
                    "botArchetype": arch,
                    "stepBefore": sb,
                    "stepAfter": sa,
                    "delta": delta,
                    "turns": turns,
                    "gameScore": game_score,
                    "inspectable": st != "playing" && bot_deck.is_some(),
                    "started": started,
                    "ended": ended,
                })
            })
            .collect();

        let mut playing_table_id: Option<String> = None;
        let mut playing_game_id: Option<String> = None;
        if let Some(active) = sqlx::query(
            "SELECT `id` FROM `ladder_games` WHERE `user` = ? AND `status` = 'playing' ORDER BY `started` DESC LIMIT 1",
        )
        .bind(&key)
        .fetch_optional(&self.pool)
        .await
        .ok()
        .flatten()
        {
            let tid: String = active.try_get(0).unwrap_or_default();
            if !tid.is_empty() && self.lobby.has_table(&tid) {
                playing_table_id = Some(tid);
            } else if !tid.is_empty() && self.lobby.table_for_game(&tid).is_some() {
                playing_game_id = Some(tid.clone());
            } else if !tid.is_empty() {
                let _ = sqlx::query(
                    "UPDATE `ladder_games` SET `status` = 'void', `ended` = ? WHERE `id` = ? AND `status` = 'playing'",
                )
                .bind(now)
                .bind(&tid)
                .execute(&self.pool)
                .await;
            }
        }
        let is_playing = playing_table_id.is_some() || playing_game_id.is_some();
        let rank_idx = (step / RANK_STEPS).clamp(0, 5) as usize;
        let floor_step = if step >= MYTHIC_STEP {
            MYTHIC_STEP
        } else if rank_idx == 0 {
            0
        } else if rank_idx == 1 {
            step - pips
        } else {
            rank_idx as i64 * RANK_STEPS
        };
        let floor_label = rank_info(floor_step).3;
        Outcome::Result(json!({
            "formats": ["standard", "pioneer", "modern", "commander", "pauper", "brawl", "legacy"],
            "format": format,
            "queue": queue,
            "rank": rank,
            "tier": tier,
            "pips": pips,
            "pipsPerTier": PIPS_PER_TIER,
            "step": step,
            "mythicStep": MYTHIC_STEP,
            "label": label,
            "peakStep": peak_step,
            "peakLabel": peak_label,
            "streak": streak,
            "won": won,
            "lost": lost,
            "drew": drew,
            "mythicRating": if step >= MYTHIC_STEP && format != "limited" { json!(rating.round() as i64) } else { Value::Null },
            "playing": is_playing,
            "playingTableId": playing_table_id,
            "playingGameId": playing_game_id,
            "recent": recent,
            "season": season,
            "seasonName": format!("Season {}", season + 1),
            "seasonEnds": season_ends,
            "seasonDaysLeft": days_left,
            "lastSeason": last_season,
            "seasons": seasons_view,
            "promotionNext": step < MYTHIC_STEP && (step + 1) % RANK_STEPS == 0,
            "promotionTarget": if step < MYTHIC_STEP { RANKS[(rank_idx + 1).min(5)] } else { "mythic" },
            "floorLabel": floor_label,
            "nextRewardRank": if step < MYTHIC_STEP { Value::String(RANKS[(rank_idx + 1).min(5)].into()) } else { Value::Null },
            "nextRewardToken": true,
            "fieldMeta": [],
            "deckStats": [],
            "archetypeStats": [],
            "contracts": [],
        }))
    }

    fn rpc_ladder_opponent(&self, caller: &Caller, params: &[Value]) -> Outcome {
        if caller.user.is_none() {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        }
        let format = params.first().and_then(Value::as_str).unwrap_or("standard");
        Outcome::Result(bot_opponent_json(format, 0))
    }

    async fn rpc_ladder_play(&self, caller: &Caller, params: &[Value], default_queue: &str) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let key = user.to_lowercase();
        let format = params.first().and_then(Value::as_str).unwrap_or("standard").trim().to_lowercase();
        let (queue, pod, player_deck) = if default_queue == "league" {
            let lpool = self.league_pool();
            self.ensure_league_tables(&lpool).await;
            let pod = params.get(2).and_then(Value::as_bool).unwrap_or(false) && format == "commander";
            let deck = match params.get(1) {
                Some(Value::String(deck_id)) if !deck_id.trim().is_empty() => {
                    let row: Option<String> =
                        sqlx::query_scalar("SELECT `deck` FROM `league_decks` WHERE `id` = ? AND `user` = ?")
                            .bind(deck_id)
                            .bind(&key)
                            .fetch_optional(&lpool)
                            .await
                            .ok()
                            .flatten();
                    match row {
                        Some(raw) => {
                            let parsed = serde_json::from_str::<Value>(&raw).unwrap_or_else(|_| json!({}));
                            if deck_has_cards(&parsed) {
                                parsed
                            } else {
                                bot_deck_for(&format, 0)
                            }
                        }
                        None => return Outcome::error(INVALID_PARAMS, "League deck not found"),
                    }
                }
                Some(v) if deck_has_cards(v) => v.clone(),
                _ => bot_deck_for(&format, 0),
            };
            ("league".to_string(), pod, deck)
        } else {
            let q = params
                .get(2)
                .and_then(Value::as_str)
                .map(|s| s.trim().to_lowercase())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| default_queue.to_string());
            let pod = (q == "pod") && format == "commander";
            let deck = match params.get(1) {
                Some(v) if deck_has_cards(v) => v.clone(),
                _ => bot_deck_for(&format, 0),
            };
            (q, pod, deck)
        };

        let player_deck_name = player_deck.get("name").and_then(Value::as_str).unwrap_or("").to_string();
        let is_commander = format == "commander";
        let is_brawl = format == "brawl";
        let wins_needed = if queue == "bo3" { 2u64 } else { 1u64 };
        let opp = bot_opponent_json(&format, 0);
        let primary_bot_deck = bot_deck_for(&format, 0);

        let mut seats =
            vec![SeatLaunch { name: user.to_string(), player_type: "HUMAN".into(), skill: 6, deck: player_deck }];
        let pod_opponents = if pod {
            let mut list = Vec::new();
            for idx in 0..3 {
                let b = bot_opponent_json(&format, idx);
                let bdeck = bot_deck_for(&format, idx);
                seats.push(SeatLaunch {
                    name: b["name"].as_str().unwrap_or("Arena Bot").to_string(),
                    player_type: "COMPUTER_MAD".into(),
                    skill: 6,
                    deck: bdeck,
                });
                list.push(b);
            }
            Some(Value::Array(list))
        } else {
            seats.push(SeatLaunch {
                name: opp["name"].as_str().unwrap_or("Arena Bot").to_string(),
                player_type: "COMPUTER_MAD".into(),
                skill: 6,
                deck: primary_bot_deck.clone(),
            });
            None
        };

        let game_type = if is_commander {
            if pod {
                "Commander Free For All"
            } else {
                "Commander Two Player Duel"
            }
        } else if is_brawl {
            "Brawl Two Player Duel"
        } else {
            "Two Player Duel"
        };
        let deck_type = format_to_deck_type(&format);
        let starting_life = if is_commander {
            40
        } else if is_brawl {
            25
        } else {
            20
        };
        let table_name =
            format!("Ranked {} ({}): {} vs {}", format, queue, user, opp["name"].as_str().unwrap_or("Arena Bot"));
        let options = json!({
            "rated": true,
            "ladder": true,
            "queue": queue,
            "format": format,
            "winsNeeded": wins_needed,
            "startingLife": starting_life,
            "rollbackTurnsAllowed": false,
            "aiSkill": 6,
            "noAdvice": "Ranked games do not allow hints.",
            "noPractice": "Ranked games do not allow practice tools.",
            "career": {
                "user": user,
                "kind": if queue == "league" { "league" } else { "ladder" },
                "opponent": opp["botId"].as_str().unwrap_or("bot-1"),
                "tier": 2,
            },
        });
        let (table_id, game_id) =
            match self.lobby.create_and_start_match(user, &table_name, game_type, deck_type, options, seats) {
                Ok(ids) => ids,
                Err(e) => return Outcome::error(INVALID_PARAMS, e),
            };

        let now = now_ms();
        let season = self.active_season(now).await;
        let _ = sqlx::query(
            "INSERT INTO `ladder_games` (`id`, `user`, `format`, `queue`, `season`, `bot`, `deck`, `status`, \
             `started`, `engine`, `bot_deck`, `bot_archetype`) \
             VALUES (?, ?, ?, ?, ?, ?, ?, 'playing', ?, 'rust', ?, ?)",
        )
        .bind(&table_id)
        .bind(&key)
        .bind(&format)
        .bind(&queue)
        .bind(season)
        .bind(opp["botId"].as_str().unwrap_or("bot-1"))
        .bind(&player_deck_name)
        .bind(now)
        .bind(primary_bot_deck.to_string())
        .bind(opp["archetype"].as_str().unwrap_or("midrange"))
        .execute(&self.pool)
        .await;
        Outcome::Result(json!({
            "tableId": table_id,
            "gameId": game_id,
            "opponent": opp,
            "podOpponents": pod_opponents.unwrap_or(Value::Null),
            "warm": [],
        }))
    }

    async fn rpc_ladder_result(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let key = user.to_lowercase();
        let table_id = params.first().and_then(Value::as_str).unwrap_or("");
        let row = sqlx::query(
            "SELECT `format`, `queue`, `status`, `bot`, `step_before`, `step_after`, `rating_before`, `rating_after` \
             FROM `ladder_games` WHERE `id` = ? AND `user` = ?",
        )
        .bind(table_id)
        .bind(&key)
        .fetch_optional(&self.pool)
        .await
        .ok()
        .flatten();
        let Some(r) = row else {
            return Outcome::Result(Value::Null);
        };
        let fmt: String = r.try_get(0).unwrap_or_default();
        let queue: String = r.try_get(1).unwrap_or_default();
        let status: String = r.try_get(2).unwrap_or_default();
        let step_before: i64 = r.try_get::<Option<i64>, _>(4).ok().flatten().unwrap_or(0);
        let step_after: i64 = r.try_get::<Option<i64>, _>(5).ok().flatten().unwrap_or(0);
        Outcome::Result(json!({
            "tableId": table_id,
            "format": fmt,
            "queue": queue,
            "status": status,
            "opponent": bot_opponent_json(&fmt, 0),
            "stepBefore": step_before,
            "stepAfter": step_after,
            "labelBefore": rank_info(step_before).3,
            "labelAfter": rank_info(step_after).3,
            "delta": step_after - step_before,
            "streakBonus": false,
        }))
    }

    async fn rpc_ladder_game_deck(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let key = user.to_lowercase();
        let game_id = params.first().and_then(Value::as_str).unwrap_or("");
        let row = sqlx::query(
            "SELECT `id`, `bot`, `bot_archetype`, `bot_deck` FROM `ladder_games` WHERE `id` = ? AND `user` = ?",
        )
        .bind(game_id)
        .bind(&key)
        .fetch_optional(&self.pool)
        .await
        .ok()
        .flatten();
        let Some(r) = row else {
            return Outcome::error(INVALID_PARAMS, "Ranked game not found");
        };
        let bot_id: String = r.try_get(1).unwrap_or_default();
        let arch: String = r.try_get::<Option<String>, _>(2).ok().flatten().unwrap_or_else(|| "midrange".into());
        let bot_deck_raw: String = r.try_get::<Option<String>, _>(3).ok().flatten().unwrap_or_else(|| "{}".into());
        let bot_deck: Value = serde_json::from_str(&bot_deck_raw).unwrap_or_else(|_| json!({}));
        let deck_name = bot_deck.get("name").and_then(Value::as_str).unwrap_or("").to_string();
        let main_cards = summarize_deck_field(&bot_deck, "cards");
        let side_cards = summarize_deck_field(&bot_deck, "sideboard");
        Outcome::Result(json!({
            "gameId": r.try_get::<String, _>(0).unwrap_or_default(),
            "botId": bot_id,
            "opponentName": display_bot_name(&bot_id),
            "deckName": deck_name,
            "archetype": arch,
            "colors": "RG",
            "tagline": "",
            "main": main_cards,
            "sideboard": side_cards,
        }))
    }

    async fn rpc_ladder_mythic_standings(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let key = user.to_lowercase();
        let format = params.first().and_then(Value::as_str).unwrap_or("standard").to_lowercase();
        let queue = params.get(1).and_then(Value::as_str).unwrap_or("open").to_lowercase();
        let season = self.active_season(now_ms()).await;
        let rows = sqlx::query(
            "SELECT s.`user`, COALESCE(r.`rating`, 1500.0), s.`won` + s.`lost` + s.`drew` \
             FROM `ladder_standing` s \
             LEFT JOIN `ladder_rating` r ON r.`subject` = ('user:' || s.`user`) \
             AND r.`format` = s.`format` AND r.`queue` = s.`queue` \
             WHERE s.`format` = ? AND s.`queue` = ? AND s.`season` = ? \
             ORDER BY COALESCE(r.`rating`, 1500.0) DESC LIMIT 50",
        )
        .bind(&format)
        .bind(&queue)
        .bind(season)
        .fetch_all(&self.pool)
        .await
        .unwrap_or_default();
        let out: Vec<Value> = rows
            .iter()
            .enumerate()
            .map(|(idx, r)| {
                let name: String = r.try_get(0).unwrap_or_default();
                json!({
                    "rank": idx + 1,
                    "name": name,
                    "rating": r.try_get::<f64, _>(1).unwrap_or(1500.0).round() as i64,
                    "bot": false,
                    "games": r.try_get::<i64, _>(2).unwrap_or(0),
                    "you": name.eq_ignore_ascii_case(&key),
                })
            })
            .collect();
        Outcome::Result(Value::Array(out))
    }

    /// Updates a player's Glicko-2 rating and ladder pips after a ranked game finishes.
    pub async fn record_ranked_outcome(&self, user: &str, queue: &str, format: &str, won: bool, opp_rating: f64) {
        let key = user.to_lowercase();
        let now = now_ms();
        let season = self.active_season(now).await;
        let row = sqlx::query(
            "SELECT `step`, `peak`, `streak`, `won`, `lost`, `drew` \
             FROM `ladder_standing` WHERE `user` = ? AND `format` = ? AND `queue` = ? AND `season` = ?",
        )
        .bind(&key)
        .bind(format)
        .bind(queue)
        .bind(season)
        .fetch_optional(&self.pool)
        .await
        .ok()
        .flatten();
        let (step, peak, streak, w, l, d) = match row {
            Some(row) => (
                row.try_get::<i64, _>(0).unwrap_or(0),
                row.try_get::<i64, _>(1).unwrap_or(0),
                row.try_get::<i64, _>(2).unwrap_or(0),
                row.try_get::<i64, _>(3).unwrap_or(0),
                row.try_get::<i64, _>(4).unwrap_or(0),
                row.try_get::<i64, _>(5).unwrap_or(0),
            ),
            None => (0, 0, 0, 0, 0, 0),
        };
        let subj = format!("user:{key}");
        let rrow = sqlx::query(
            "SELECT `rating`, `rd`, `games` FROM `ladder_rating` WHERE `subject` = ? AND `format` = ? AND `queue` = ?",
        )
        .bind(&subj)
        .bind(format)
        .bind(queue)
        .fetch_optional(&self.pool)
        .await
        .ok()
        .flatten();
        let (r, rd, games) = match rrow {
            Some(rr) => (
                rr.try_get::<f64, _>(0).unwrap_or(1500.0),
                rr.try_get::<f64, _>(1).unwrap_or(200.0),
                rr.try_get::<i64, _>(2).unwrap_or(0),
            ),
            None => (1500.0, 200.0, 0),
        };
        let (new_r, new_rd) = update_glicko2(r, rd, opp_rating, 150.0, if won { 1.0 } else { 0.0 });
        let (new_step, new_streak) = ladder_step_after(step, streak, won);
        let new_peak = peak.max(new_step);
        let _ = sqlx::query(
            "INSERT OR REPLACE INTO `ladder_standing` \
             (`user`, `format`, `queue`, `season`, `step`, `peak`, `streak`, `won`, `lost`, `drew`, `updated`) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&key)
        .bind(format)
        .bind(queue)
        .bind(season)
        .bind(new_step)
        .bind(new_peak)
        .bind(new_streak)
        .bind(w + i64::from(won))
        .bind(l + i64::from(!won))
        .bind(d)
        .bind(now)
        .execute(&self.pool)
        .await;
        let _ = sqlx::query(
            "INSERT OR REPLACE INTO `ladder_rating` \
             (`subject`, `format`, `queue`, `rating`, `rd`, `volatility`, `games`, `updated`) \
             VALUES (?, ?, ?, ?, ?, 0.06, ?, ?)",
        )
        .bind(&subj)
        .bind(format)
        .bind(queue)
        .bind(new_r)
        .bind(new_rd)
        .bind(games + 1)
        .bind(now)
        .execute(&self.pool)
        .await;
    }

    /// Completes a ladder or league match if `table_id` / `game_id` matches a `ladder_games` entry or
    /// if `options` marks the table as ranked/ladder.
    pub async fn finish_match(
        &self,
        table_id: &str,
        game_id: &str,
        match_winner: Option<&str>,
        options: &Value,
        seats: &[(String, bool)],
        turns: u32,
    ) -> bool {
        let row = sqlx::query(
            "SELECT `id`, `user`, `format`, `queue`, `season` \
             FROM `ladder_games` WHERE (`id` = ? OR `id` = ?) AND `status` = 'playing' LIMIT 1",
        )
        .bind(table_id)
        .bind(game_id)
        .fetch_optional(&self.pool)
        .await
        .ok()
        .flatten();
        if let Some(r) = row {
            let lg_id: String = r.try_get(0).unwrap_or_default();
            let user_key: String = r.try_get::<String, _>(1).unwrap_or_default().to_lowercase();
            let format: String = r.try_get(2).unwrap_or_else(|_| "standard".into());
            let queue: String = r.try_get(3).unwrap_or_else(|_| "open".into());
            let season: i64 = r.try_get(4).unwrap_or(0);
            let subj = format!("user:{user_key}");
            let step_before: i64 = sqlx::query_scalar(
                "SELECT `step` FROM `ladder_standing` WHERE `user` = ? AND `format` = ? AND `queue` = ? AND `season` = ?",
            )
            .bind(&user_key)
            .bind(&format)
            .bind(&queue)
            .bind(season)
            .fetch_optional(&self.pool)
            .await
            .ok()
            .flatten()
            .unwrap_or(0);
            let rating_before: f64 = sqlx::query_scalar(
                "SELECT `rating` FROM `ladder_rating` WHERE `subject` = ? AND `format` = ? AND `queue` = ?",
            )
            .bind(&subj)
            .bind(&format)
            .bind(&queue)
            .fetch_optional(&self.pool)
            .await
            .ok()
            .flatten()
            .unwrap_or(1500.0);

            let (status, step_after, rating_after) = match match_winner.filter(|w| !w.is_empty()) {
                Some(winner) => {
                    let won = winner.eq_ignore_ascii_case(&user_key);
                    self.record_ranked_outcome(&user_key, &queue, &format, won, 1500.0).await;
                    let after: i64 = sqlx::query_scalar(
                        "SELECT `step` FROM `ladder_standing` WHERE `user` = ? AND `format` = ? AND `queue` = ? AND `season` = ?",
                    )
                    .bind(&user_key)
                    .bind(&format)
                    .bind(&queue)
                    .bind(season)
                    .fetch_optional(&self.pool)
                    .await
                    .ok()
                    .flatten()
                    .unwrap_or(step_before);
                    let r_after: f64 = sqlx::query_scalar(
                        "SELECT `rating` FROM `ladder_rating` WHERE `subject` = ? AND `format` = ? AND `queue` = ?",
                    )
                    .bind(&subj)
                    .bind(&format)
                    .bind(&queue)
                    .fetch_optional(&self.pool)
                    .await
                    .ok()
                    .flatten()
                    .unwrap_or(rating_before);
                    (if won { "won" } else { "lost" }, after, r_after)
                }
                None => ("draw", step_before, rating_before),
            };
            let _ = sqlx::query(
                "UPDATE `ladder_games` SET `status` = ?, `ended` = ?, `step_before` = ?, `step_after` = ?, \
                 `rating_before` = ?, `rating_after` = ?, `turns` = ? WHERE `id` = ?",
            )
            .bind(status)
            .bind(now_ms())
            .bind(step_before)
            .bind(step_after)
            .bind(rating_before)
            .bind(rating_after)
            .bind(i64::from(turns))
            .bind(&lg_id)
            .execute(&self.pool)
            .await;
            return true;
        }

        let is_ranked = options.get("rated").and_then(Value::as_bool) == Some(true)
            || options.get("ladder").and_then(Value::as_bool) == Some(true)
            || options.get("queue").and_then(Value::as_str).is_some_and(|s| !s.is_empty());
        if !is_ranked {
            return false;
        }
        let queue = options.get("queue").and_then(Value::as_str).unwrap_or("open").to_lowercase();
        let format = options.get("format").and_then(Value::as_str).unwrap_or("standard").to_lowercase();
        if let Some(winner) = match_winner.filter(|w| !w.is_empty()) {
            for (name, human) in seats {
                if *human {
                    self.record_ranked_outcome(name, &queue, &format, name.eq_ignore_ascii_case(winner), 1500.0).await;
                }
            }
        }
        true
    }
}

/// Standard single-game Glicko-2 update step.
pub fn update_glicko2(rating: f64, rd: f64, opp_rating: f64, opp_rd: f64, score: f64) -> (f64, f64) {
    const SCALE: f64 = 173.7178;
    let mu = (rating - 1500.0) / SCALE;
    let phi = (rd / SCALE).max(0.2);
    let mu_j = (opp_rating - 1500.0) / SCALE;
    let phi_j = (opp_rd / SCALE).max(0.2);
    let g = 1.0 / (1.0 + 3.0 * phi_j * phi_j / (std::f64::consts::PI * std::f64::consts::PI)).sqrt();
    let e = 1.0 / (1.0 + (-g * (mu - mu_j)).exp());
    let v = 1.0 / (g * g * e * (1.0 - e));
    let phi_star = (phi * phi + 0.06 * 0.06).sqrt();
    let new_phi = 1.0 / (1.0 / (phi_star * phi_star) + 1.0 / v).sqrt();
    let new_mu = mu + new_phi * new_phi * g * (score - e);
    ((new_mu * SCALE + 1500.0).clamp(100.0, 3500.0), (new_phi * SCALE).clamp(35.0, 350.0))
}

fn season_config() -> ((i64, u32, u32), i64) {
    let start =
        std::env::var("XMAGE_SEASON_START").ok().and_then(|s| parse_iso_date(s.trim())).unwrap_or(DEFAULT_SEASON_START);
    let months = std::env::var("XMAGE_SEASON_MONTHS")
        .ok()
        .and_then(|s| s.trim().parse::<i64>().ok())
        .filter(|&m| (1..=24).contains(&m))
        .unwrap_or(DEFAULT_SEASON_MONTHS);
    (start, months)
}

fn parse_iso_date(s: &str) -> Option<(i64, u32, u32)> {
    let mut parts = s.split('-');
    let y = parts.next()?.parse::<i64>().ok()?;
    let m = parts.next()?.parse::<u32>().ok()?;
    let d = parts.next()?.parse::<u32>().ok()?;
    if parts.next().is_some() || !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    Some((y, m, d))
}

fn days_in_month(year: i64, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 {
                29
            } else {
                28
            }
        }
        _ => 30,
    }
}

/// `Seasons.index(now)`: counts whole seasons elapsed since `XMAGE_SEASON_START` (default 2026-11-01, 2 months).
pub fn calendar_season(now: i64) -> i64 {
    let ((sy, sm, sd), len_months) = season_config();
    let days = now.div_euclid(DAY_MS);
    let (y, m, d) = crate::support::civil(days);
    let (sm_i, sd_i) = (i64::from(sm), i64::from(sd));
    if (y, m, d) < (sy, sm_i, sd_i) {
        return 0;
    }
    let elapsed_months = (y - sy) * 12 + (m - sm_i) - i64::from(d < sd_i);
    (elapsed_months / len_months).max(0)
}

/// `Seasons.endsAt(season)`: UTC ms when `season + 1` starts.
pub fn season_ends_ms(season: i64) -> i64 {
    let ((sy, sm, sd), len_months) = season_config();
    let total = sy * 12 + (i64::from(sm) - 1) + (season + 1) * len_months;
    let ey = total.div_euclid(12);
    let em = (total.rem_euclid(12) + 1) as u32;
    let ed = sd.min(days_in_month(ey, em));
    crate::support::days_from_civil(ey, i64::from(em), i64::from(ed)) * DAY_MS
}

/// `LadderRank.after(step, streak, won)` exact rank/tier floor & streak rules.
fn ladder_step_after(step: i64, streak: i64, won: bool) -> (i64, i64) {
    let rank = (step / RANK_STEPS).clamp(0, 5);
    if won {
        let next_streak = streak + 1;
        let bonus = next_streak >= 3 && rank <= 2;
        let next = (step + if bonus { 2 } else { 1 }).min(MYTHIC_STEP);
        (next, next_streak)
    } else if rank == 0 || step >= MYTHIC_STEP {
        (step, 0)
    } else if rank == 1 {
        let tier_floor = step - (step % PIPS_PER_TIER);
        ((step - 1).max(tier_floor), 0)
    } else {
        let rank_floor = rank * RANK_STEPS;
        ((step - 1).max(rank_floor), 0)
    }
}

/// `LadderRank.placement(step)`
fn placement_after_reset(step: i64) -> i64 {
    let rank = (step.max(0) / RANK_STEPS).clamp(0, 5);
    if rank >= 4 {
        3 * RANK_STEPS
    } else if rank >= 1 {
        step.min((rank - 1) * RANK_STEPS + if rank == 1 { 3 * PIPS_PER_TIER } else { 0 })
    } else {
        step.max(0)
    }
}

fn display_bot_name(bot_id: &str) -> String {
    let trimmed = bot_id.trim();
    if trimmed.is_empty() {
        return "Ladder Bot".into();
    }
    trimmed
        .split('-')
        .filter(|part| !part.is_empty())
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn rank_info(step: i64) -> (&'static str, i64, i64, String) {
    if step >= MYTHIC_STEP {
        return ("mythic", 0, 0, "Mythic".into());
    }
    let steps_per_rank = 4 * PIPS_PER_TIER;
    let rank_idx = (step / steps_per_rank).clamp(0, 4) as usize;
    let within = step % steps_per_rank;
    let tier = 4 - (within / PIPS_PER_TIER);
    let pips = within % PIPS_PER_TIER;
    let rank = RANKS[rank_idx];
    let mut cap = rank.to_string();
    if let Some(first) = cap.get_mut(0..1) {
        first.make_ascii_uppercase();
    }
    (rank, tier, pips, format!("{cap} {tier}"))
}

fn default_league_starters(format: &str) -> Value {
    json!([
        {"id": format!("{format}-aggro"), "name": "Ember Rush", "colors": "R"},
        {"id": format!("{format}-midrange"), "name": "Verdant Guard", "colors": "GW"},
        {"id": format!("{format}-control"), "name": "Tidebound Control", "colors": "UB"},
    ])
}

fn bot_opponent_json(format: &str, idx: usize) -> Value {
    let roster = [
        ("bot-ember", "Kira", "Mono-Red Aggro", "R", "aggro", "tier2"),
        ("bot-vale", "Soren", "Golgari Midrange", "BG", "midrange", "meta"),
        ("bot-spire", "Lyra", "Azorius Control", "WU", "control", "meta"),
    ];
    let (id, name, deck, colors, arch, tier) = roster[idx % roster.len()];
    json!({
        "botId": format!("{id}-{format}"),
        "name": name,
        "deckName": deck,
        "colors": colors,
        "search": "half",
        "archetype": arch,
        "tier": tier,
        "tagline": format!("Ranked {format} challenger"),
        "keyCards": [],
        "deckHidden": true,
    })
}

fn deck_has_cards(deck: &Value) -> bool {
    deck.get("cards").and_then(Value::as_array).is_some_and(|a| !a.is_empty())
}

fn format_to_deck_type(format: &str) -> &'static str {
    match format {
        "pioneer" => "Constructed - Pioneer",
        "modern" => "Constructed - Modern",
        "legacy" => "Constructed - Legacy",
        "vintage" => "Constructed - Vintage",
        "pauper" => "Constructed - Pauper",
        "commander" => "Constructed - Commander",
        "brawl" => "Constructed - Brawl",
        _ => "Constructed - Standard",
    }
}

fn bot_deck_for(format: &str, idx: usize) -> Value {
    if format == "commander" {
        let (cmdr, basic, spells): (&str, &str, &[(&str, u32)]) = match idx % 3 {
            0 => (
                "Krenko, Mob Boss",
                "Mountain",
                &[("Raging Goblin", 15), ("Goblin Piker", 15), ("Lightning Bolt", 15), ("Shock", 15)],
            ),
            1 => (
                "Meren of Clan Nel Toth",
                "Swamp",
                &[("Walking Corpse", 15), ("Vampire Nighthawk", 15), ("Doom Blade", 15), ("Sign in Blood", 15)],
            ),
            _ => (
                "Talrand, Sky Summoner",
                "Island",
                &[("Wind Drake", 15), ("Air Elemental", 15), ("Unsummon", 15), ("Opt", 15)],
            ),
        };
        let mut cards: Vec<Value> = vec![
            json!({"cardName": basic, "amount": 37}),
            json!({"cardName": "Sol Ring", "amount": 1}),
            json!({"cardName": "Arcane Signet", "amount": 1}),
        ];
        for (c, n) in spells {
            cards.push(json!({"cardName": c, "amount": n}));
        }
        return json!({
            "name": format!("{cmdr} Ranked"),
            "commanders": [{"cardName": cmdr, "amount": 1}],
            "cards": cards,
            "sideboard": [],
        });
    }
    type CardCountList<'a> = &'a [(&'a str, u32)];
    let (name, main, side): (&str, CardCountList<'_>, CardCountList<'_>) = match idx % 3 {
        0 => (
            "Mono-Red Aggro",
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
            &[("Shock", 4), ("Lava Spike", 4), ("Hill Giant", 4), ("Mountain", 3)],
        ),
        1 => (
            "Golgari Midrange",
            &[
                ("Swamp", 12),
                ("Forest", 12),
                ("Llanowar Elves", 4),
                ("Grizzly Bears", 4),
                ("Walking Corpse", 4),
                ("Vampire Nighthawk", 4),
                ("Doom Blade", 4),
                ("Giant Growth", 4),
                ("Gravedigger", 4),
                ("Craw Wurm", 4),
                ("Sign in Blood", 4),
            ],
            &[("Duress", 4), ("Murder", 4), ("Doom Blade", 4), ("Swamp", 3)],
        ),
        _ => (
            "Azorius Control",
            &[
                ("Plains", 12),
                ("Island", 12),
                ("Wind Drake", 4),
                ("Serra Angel", 4),
                ("Counterspell", 4),
                ("Unsummon", 4),
                ("Pacifism", 4),
                ("Opt", 4),
                ("Divination", 4),
                ("Air Elemental", 4),
                ("Swords to Plowshares", 4),
            ],
            &[("Counterspell", 4), ("Pacifism", 4), ("Unsummon", 4), ("Island", 3)],
        ),
    };
    json!({
        "name": name,
        "cards": main.iter().map(|(c, n)| json!({"cardName": c, "amount": n})).collect::<Vec<_>>(),
        "sideboard": side.iter().map(|(c, n)| json!({"cardName": c, "amount": n})).collect::<Vec<_>>(),
    })
}

fn collect_deck_card_needs(deck: &Value) -> HashMap<String, (i64, String, String, String)> {
    let mut needs: HashMap<String, (i64, String, String, String)> = HashMap::new();
    for field in ["cards", "sideboard", "commanders"] {
        let Some(arr) = deck.get(field).and_then(Value::as_array) else { continue };
        for item in arr {
            let (name, qty, set_code, card_number, rarity) = if let Some(s) = item.as_str() {
                (s.trim().to_string(), 1i64, String::new(), String::new(), String::new())
            } else if let Some(n) = item.get("cardName").or_else(|| item.get("name")).and_then(Value::as_str) {
                (
                    n.trim().to_string(),
                    item.get("amount").or_else(|| item.get("quantity")).and_then(Value::as_i64).unwrap_or(1).max(1),
                    item.get("setCode").and_then(Value::as_str).unwrap_or("").trim().to_string(),
                    item.get("cardNumber").and_then(Value::as_str).unwrap_or("").trim().to_string(),
                    item.get("rarity").and_then(Value::as_str).unwrap_or("").trim().to_string(),
                )
            } else {
                continue;
            };
            if name.is_empty() {
                continue;
            }
            let entry = needs.entry(name).or_insert((0, set_code.clone(), card_number.clone(), rarity.clone()));
            entry.0 += qty;
            if entry.1.is_empty() && !set_code.is_empty() {
                entry.1 = set_code;
            }
            if entry.2.is_empty() && !card_number.is_empty() {
                entry.2 = card_number;
            }
            if entry.3.is_empty() && !rarity.is_empty() {
                entry.3 = rarity;
            }
        }
    }
    needs
}

async fn normalize_rarity(
    raw: &str,
    name: &str,
    catalog: Option<&Catalog>,
    set_code: &str,
    card_number: &str,
) -> String {
    if is_basic_land_name(name) {
        return "land".into();
    }
    let mut r = raw.trim().to_ascii_uppercase();
    if r.is_empty() {
        if let (Some(cat), false, false) = (catalog, set_code.is_empty(), card_number.is_empty()) {
            if let Ok(Some((_, _, _, cat_rarity, basic))) = cat.printing(set_code, card_number).await {
                if basic {
                    return "land".into();
                }
                r = cat_rarity.to_ascii_uppercase();
            }
        }
    }
    match r.as_str() {
        "LAND" => "land".into(),
        "UNCOMMON" => "uncommon".into(),
        "RARE" | "SPECIAL" | "BONUS" => "rare".into(),
        "MYTHIC" => "mythic".into(),
        _ => "common".into(),
    }
}

fn summarize_deck_field(deck: &Value, field: &str) -> Vec<Value> {
    let Some(arr) = deck.get(field).and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut counts: HashMap<String, i64> = HashMap::new();
    for item in arr {
        if let Some(s) = item.as_str() {
            *counts.entry(s.to_string()).or_default() += 1;
        } else if let Some(n) = item.get("cardName").or_else(|| item.get("name")).and_then(Value::as_str) {
            let qty = item.get("amount").or_else(|| item.get("quantity")).and_then(Value::as_i64).unwrap_or(1).max(1);
            *counts.entry(n.to_string()).or_default() += qty;
        }
    }
    let mut out: Vec<(String, i64)> = counts.into_iter().collect();
    out.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    out.into_iter().map(|(name, amount)| json!({"name": name, "amount": amount})).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::EventManager;
    use crate::game_api::GameManager;
    use crate::session::ServerConfig;

    fn req(method: &str, params: Vec<Value>) -> Request {
        Request { id: Some(json!(1)), method: method.into(), params }
    }

    #[tokio::test]
    async fn home_league_and_ladder_glicko_flow() {
        let sessions = SessionManager::in_memory(ServerConfig::default()).await.unwrap();
        let lobby = LobbyManager::in_memory(sessions.clone(), EventManager::new()).await.unwrap();
        let games = GameManager::new(std::env::temp_dir(), sessions.clone(), lobby.clone());
        let solo = SoloManager::in_memory(sessions.clone(), lobby.clone(), games).await.unwrap();
        let ladder = LadderManager::in_memory(sessions, lobby, solo).await.unwrap();
        let alice = Caller { user: Some("Alice".into()), connection: 1, ..Caller::default() };

        // Home layout roundtrip
        let layout =
            json!({"v": 1, "preset": "casual", "items": [{"key": "w1", "id": "recent", "size": "md"}]}).to_string();
        assert!(matches!(
            ladder.call(&alice, &req("homeLayoutSet", vec![json!(layout)]), None).await,
            Outcome::Result(_)
        ));
        assert!(matches!(
            ladder.call(&alice, &req("homeLayoutGet", vec![]), None).await,
            Outcome::Result(Value::String(_))
        ));

        // League start & deck save
        assert!(matches!(
            ladder.call(&alice, &req("leagueStart", vec![json!("standard"), json!(["standard-aggro"])]), None).await,
            Outcome::Result(_)
        ));
        let Outcome::Result(decks) = ladder.call(&alice, &req("leagueDecks", vec![json!("standard")]), None).await
        else {
            panic!("expected decks");
        };
        assert_eq!(decks.as_array().unwrap().len(), 1);

        // Glicko-2 rating update + ladderState
        ladder.record_ranked_outcome("Alice", "open", "standard", true, 1550.0).await;
        let Outcome::Result(st) =
            ladder.call(&alice, &req("ladderState", vec![json!("standard"), json!("open")]), None).await
        else {
            panic!("expected ladder state");
        };
        assert_eq!(st["won"].as_i64(), Some(1));
        assert_eq!(st["step"].as_i64(), Some(1));
    }

    #[tokio::test]
    async fn ladder_and_league_play_create_real_tables_and_league_state_reads_career_profile() {
        use crate::career_modes::CareerModesManager;
        use crate::session::PushEvent;

        let sessions = SessionManager::in_memory(ServerConfig::default()).await.unwrap();
        let lobby = LobbyManager::in_memory(sessions.clone(), EventManager::new()).await.unwrap();
        let games = GameManager::new(std::env::temp_dir(), sessions.clone(), lobby.clone());
        let solo = SoloManager::in_memory(sessions.clone(), lobby.clone(), games).await.unwrap();
        let cm = CareerModesManager::in_memory(sessions.clone()).await.unwrap();
        let ladder = LadderManager::in_memory(sessions.clone(), lobby.clone(), solo)
            .await
            .unwrap()
            .with_career(cm.pool().clone());

        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        sessions.register_connection(1, "127.0.0.1", tx);
        let alice = Caller { user: Some("Alice".into()), ip: "127.0.0.1".into(), connection: 1, ..Caller::default() };
        sessions.call(&alice, &req("connectUser", vec![json!("Alice"), json!(""), json!("s1")])).await;

        // Seed real profile balances in career.db
        sqlx::query(
            "INSERT INTO `profile` (`user`, `created`, `starter`, `coins`, `wc_common`, `wc_uncommon`, `wc_rare`, `wc_mythic`, `pack_tokens`) \
             VALUES ('alice', 1000, 'red', 175, 1, 2, 1, 1, 4)",
        )
        .execute(cm.pool())
        .await
        .unwrap();

        // leagueState reads actual profile balances instead of hardcoded constants
        let Outcome::Result(ls) = ladder.call(&alice, &req("leagueState", vec![]), None).await else {
            panic!("expected leagueState");
        };
        assert_eq!(ls["coins"], 175);
        assert_eq!(ls["packTokens"], 4);
        assert_eq!(ls["wildcards"], json!({"common": 1, "uncommon": 2, "rare": 1, "mythic": 1}));

        // Save a League deck with missing cards and craft them using real profile wildcards + coins
        let deck_payload = json!({
            "name": "Red League",
            "cards": [
                {"cardName": "Mountain", "amount": 20},
                {"cardName": "Lightning Bolt", "amount": 2, "rarity": "COMMON"},
                {"cardName": "Serra Angel", "amount": 1, "rarity": "UNCOMMON"},
                {"cardName": "Shivan Dragon", "amount": 1, "rarity": "RARE"},
            ],
            "sideboard": [],
        });
        let Outcome::Result(saved) = ladder
            .call(
                &alice,
                &req("leagueSaveDeck", vec![json!(""), json!("Red League"), json!("standard"), deck_payload]),
                None,
            )
            .await
        else {
            panic!("expected leagueSaveDeck");
        };
        let deck_id = saved["id"].as_str().unwrap().to_string();

        let Outcome::Result(crafted) =
            ladder.call(&alice, &req("leagueCraftMissing", vec![json!(deck_id)]), None).await
        else {
            panic!("expected leagueCraftMissing");
        };
        assert_eq!(crafted["crafted"], 4);
        // 1 common wildcard + 25 coins for 2nd common, 1 uncommon wildcard, 1 rare wildcard
        assert_eq!(crafted["coins"], 150);
        assert_eq!(crafted["wildcards"], json!({"common": 0, "uncommon": 1, "rare": 0, "mythic": 1}));

        // Verify leagueState reflects deducted balances
        let Outcome::Result(ls2) = ladder.call(&alice, &req("leagueState", vec![]), None).await else {
            panic!("expected leagueState");
        };
        assert_eq!(ls2["coins"], 150);
        assert_eq!(ls2["wildcards"]["rare"], 0);

        // Unaffordable craft is rejected cleanly
        let expensive = json!({
            "name": "Expensive",
            "cards": [{"cardName": "Black Lotus", "amount": 1, "rarity": "RARE"}],
            "sideboard": [],
        });
        let Outcome::Result(saved2) = ladder
            .call(
                &alice,
                &req("leagueSaveDeck", vec![json!(""), json!("Expensive"), json!("standard"), expensive]),
                None,
            )
            .await
        else {
            panic!("expected leagueSaveDeck");
        };
        let deck_id_2 = saved2["id"].as_str().unwrap().to_string();
        assert!(matches!(
            ladder.call(&alice, &req("leagueCraftMissing", vec![json!(deck_id_2)]), None).await,
            Outcome::Error { code: INVALID_PARAMS, .. }
        ));

        // ladderPlay creates a real LobbyManager table + emits HOST_GAME / START_GAME with real opponent deck
        let Outcome::Result(lp) = ladder.call(&alice, &req("ladderPlay", vec![json!("standard")]), None).await else {
            panic!("expected ladderPlay");
        };
        let l_tid = lp["tableId"].as_str().unwrap();
        let l_gid = lp["gameId"].as_str().unwrap();
        let l_table = lobby.table_for_game(l_gid).expect("ladderPlay should create real lobby table");
        assert_eq!(l_table.table_id, l_tid);
        let PushEvent::Event(l_host) = rx.try_recv().unwrap() else { panic!("expected HOST_GAME") };
        assert_eq!(l_host["method"], "HOST_GAME");
        assert_eq!(l_host["objectId"], l_gid);
        assert!(!l_host["data"]["seats"][1]["deck"].as_array().unwrap().is_empty());
        let PushEvent::Event(l_start) = rx.try_recv().unwrap() else { panic!("expected START_GAME") };
        assert_eq!(l_start["method"], "START_GAME");
        assert_eq!(l_start["data"]["currentTableId"], l_tid);

        // ladderGameDeck exposes the stored opponent decklist
        let Outcome::Result(gdeck) = ladder.call(&alice, &req("ladderGameDeck", vec![json!(l_tid)]), None).await else {
            panic!("expected ladderGameDeck");
        };
        assert!(!gdeck["main"].as_array().unwrap().is_empty());

        // leaguePlay creates a real LobbyManager table with the saved League deck
        let Outcome::Result(lgp) =
            ladder.call(&alice, &req("leaguePlay", vec![json!("standard"), json!(deck_id)]), None).await
        else {
            panic!("expected leaguePlay");
        };
        let lg_tid = lgp["tableId"].as_str().unwrap();
        let lg_gid = lgp["gameId"].as_str().unwrap();
        let lg_table = lobby.table_for_game(lg_gid).expect("leaguePlay should create real lobby table");
        assert_eq!(lg_table.table_id, lg_tid);
        let PushEvent::Event(lg_host) = rx.try_recv().unwrap() else { panic!("expected HOST_GAME") };
        assert_eq!(lg_host["method"], "HOST_GAME");
        assert_eq!(lg_host["data"]["career"]["kind"], "league");
        let PushEvent::Event(lg_start) = rx.try_recv().unwrap() else { panic!("expected START_GAME") };
        assert_eq!(lg_start["method"], "START_GAME");
    }

    #[tokio::test]
    async fn ladder_reads_java_standing_rating_games_and_season_zero() {
        let sessions = SessionManager::in_memory(ServerConfig::default()).await.unwrap();
        let lobby = LobbyManager::in_memory(sessions.clone(), EventManager::new()).await.unwrap();
        let games = GameManager::new(std::env::temp_dir(), sessions.clone(), lobby.clone());
        let solo = SoloManager::in_memory(sessions.clone(), lobby.clone(), games).await.unwrap();
        let ladder = LadderManager::in_memory(sessions, lobby, solo).await.unwrap();
        let neri = Caller { user: Some("Neri".into()), connection: 1, ..Caller::default() };

        // Seed Java's exact schema rows (season 0, singular `ladder_standing`, `user:` prefix in `ladder_rating`)
        sqlx::query(
            "INSERT INTO ladder_standing (user, format, queue, season, step, peak, streak, won, lost, drew, updated) \
             VALUES ('neri', 'standard', 'open', 0, 75, 75, 2, 130, 89, 0, 1798300000000)",
        )
        .execute(&ladder.pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO ladder_rating (subject, format, queue, rating, rd, volatility, games, updated) \
             VALUES ('user:neri', 'standard', 'open', 1718.5, 78.5, 0.06, 219, 1798300000000)",
        )
        .execute(&ladder.pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO ladder_games (id, user, format, queue, season, bot, deck, status, started, ended, step_before, step_after, rating_before, rating_after, engine, bot_deck, bot_archetype, turns, game_score) \
             VALUES ('tbl-1', 'neri', 'standard', 'open', 0, 'standard-l-tier2-boros-convoke-s7-g2', 'My Deck', 'won', 1798299900000, 1798300000000, 74, 75, 1700.0, 1718.5, 'rust', '{\"name\":\"Boros Convoke\",\"cards\":[]}', 'aggro', 6, '1-0')",
        )
        .execute(&ladder.pool)
        .await
        .unwrap();

        let Outcome::Result(st) =
            ladder.call(&neri, &req("ladderState", vec![json!("standard"), json!("open")]), None).await
        else {
            panic!("expected ladderState");
        };
        assert_eq!(st["season"], json!(0));
        assert_eq!(st["seasonName"], json!("Season 1"));
        assert_eq!(st["step"], json!(75));
        assert_eq!(st["label"], json!("Diamond 2"));
        assert_eq!(st["won"], json!(130));
        assert_eq!(st["lost"], json!(89));
        assert_eq!(st["recent"].as_array().unwrap().len(), 1);
        assert_eq!(st["recent"][0]["delta"], json!(1));
        assert_eq!(st["recent"][0]["inspectable"], json!(true));
        assert_eq!(st["floorLabel"], json!("Diamond 4"));

        let Outcome::Result(standings) =
            ladder.call(&neri, &req("ladderMythicStandings", vec![json!("standard"), json!("open")]), None).await
        else {
            panic!("expected ladderMythicStandings");
        };
        assert_eq!(standings[0]["name"], json!("neri"));
        assert_eq!(standings[0]["rating"], json!(1719));
        assert_eq!(standings[0]["you"], json!(true));
        assert_eq!(standings[0]["games"], json!(219));
    }
}
