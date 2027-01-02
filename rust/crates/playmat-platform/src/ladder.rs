//! Stage 3C: Home widget layout & activity (3 RPCs), Career League (8 RPCs),
//! and Ranked Ladder with BotRoster, Glicko-2 ratings, anti-stuck matchmaking,
//! seasonal analytics, and rewards (7 RPCs).

use crate::career_content::resolve_career_dir;
use crate::catalog::Catalog;
use crate::ladder_roster::{
    self, bot_queue, glicko2_idle, glicko2_update, pick_opponent, pick_pod, resolve_ladder_dir, resolve_league_path,
    BotRoster, GlickoRating, LadderBot, LeagueConfig, RecentGame, BOT_MIN_RD, HISTORY_LIMIT, MAX_RD, PLAYER_MIN_RD,
    START_LEAGUE, START_OPEN, START_VOLATILITY,
};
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
use std::sync::{Arc, Mutex, RwLock};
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

const LEAGUE_METHODS: &[&str] = &[
    "leagueState",
    "leagueStart",
    "leagueSets",
    "leagueOpen",
    "leagueDecks",
    "leagueSaveDeck",
    "leagueCraftMissing",
    "leagueDeleteDeck",
    "leaguePlay",
];

const HOME_LAYOUT_KEY: &str = "home.layout";
const HOME_MAX_JSON: usize = 8192;
const HOME_MAX_WIDGETS: usize = 24;
const DAY_MS: i64 = 24 * 60 * 60 * 1000;
const RANKS: [&str; 6] = ["bronze", "silver", "gold", "platinum", "diamond", "mythic"];
const TOKEN_RANKS: [&str; 3] = ["gold", "diamond", "mythic"];
const PIPS_PER_TIER: i64 = 4;
const RANK_STEPS: i64 = 4 * PIPS_PER_TIER;
const MYTHIC_STEP: i64 = 5 * RANK_STEPS;
const DEFAULT_SEASON_START: (i64, u32, u32) = (2026, 11, 1);
const DEFAULT_SEASON_MONTHS: i64 = 2;
const LEAGUE_LIFETIME_SEASON: i64 = -1;
const LEAGUE_MAX_DECKS: usize = 40;
const LEAGUE_MAX_NAME: usize = 60;
const LEAGUE_WINS_PER_WILDCARD: i64 = 5;
const LEAGUE_PACK_PRICE: i64 = 100;
const LEAGUE_MIXED: &str = "mixed";
const LEAGUE_PACKS_STAT: &str = "league_packs";
const PLAYSET: i64 = 4;
const MAX_CACHED_RESULTS: usize = 500;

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

const CAREER_AUX_TABLES_SQL: &[&str] = &[
    "CREATE TABLE IF NOT EXISTS `cards` (`user` TEXT NOT NULL, `set_code` TEXT NOT NULL, \
     `card_number` TEXT NOT NULL, `name` TEXT NOT NULL, `rarity` TEXT NOT NULL, \
     `count` INTEGER NOT NULL, PRIMARY KEY (`user`, `set_code`, `card_number`))",
    "CREATE TABLE IF NOT EXISTS `stats` (`user` TEXT NOT NULL, `counter` TEXT NOT NULL, \
     `value` INTEGER NOT NULL, PRIMARY KEY (`user`, `counter`))",
    "CREATE TABLE IF NOT EXISTS `unlocks` (`user` TEXT NOT NULL, `kind` TEXT NOT NULL, \
     `item` TEXT NOT NULL, `at` INTEGER NOT NULL, PRIMARY KEY (`user`, `kind`, `item`))",
];

#[derive(Debug, Clone)]
struct LadderCosmeticItem {
    rank: String,
    kind: String,
    id: String,
}

pub struct LadderManager {
    pool: SqlitePool,
    #[allow(dead_code)]
    sessions: Arc<SessionManager>,
    lobby: Arc<LobbyManager>,
    solo: Arc<SoloManager>,
    career_pool: RwLock<Option<SqlitePool>>,
    roster: Arc<BotRoster>,
    league_cfg: Arc<LeagueConfig>,
    ladder_cosmetics: Vec<LadderCosmeticItem>,
    results_cache: Mutex<HashMap<String, Value>>,
    results_order: Mutex<Vec<String>>,
    #[cfg(test)]
    clock_override: std::sync::atomic::AtomicI64,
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
        let ladder_dir = resolve_ladder_dir();
        let career_dir = resolve_career_dir();
        let league_path = resolve_league_path();
        let roster = Arc::new(BotRoster::load(ladder_dir, career_dir.clone()));
        let league_cfg = Arc::new(LeagueConfig::load(league_path.as_deref()));
        let ladder_cosmetics = load_ladder_cosmetics(career_dir.as_deref());
        Ok(Arc::new(Self {
            pool,
            sessions,
            lobby,
            solo,
            career_pool: RwLock::new(None),
            roster,
            league_cfg,
            ladder_cosmetics,
            results_cache: Mutex::new(HashMap::new()),
            results_order: Mutex::new(Vec::new()),
            #[cfg(test)]
            clock_override: std::sync::atomic::AtomicI64::new(0),
        }))
    }

    fn now(&self) -> i64 {
        #[cfg(test)]
        {
            let v = self.clock_override.load(std::sync::atomic::Ordering::Relaxed);
            if v != 0 {
                return v;
            }
        }
        now_ms()
    }

    #[cfg(test)]
    fn set_clock_ms(&self, ms: i64) {
        self.clock_override.store(ms, std::sync::atomic::Ordering::Relaxed);
    }

    pub fn roster(&self) -> Arc<BotRoster> {
        self.roster.clone()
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

    async fn ensure_career_aux_tables(&self, pool: &SqlitePool) {
        for q in CAREER_AUX_TABLES_SQL {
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

    async fn career_enabled(&self) -> bool {
        if self.sessions.config.career_env_off {
            return false;
        }
        let val = match self.sessions.setting_value("runtime.career").await {
            Some(v) => Some(v),
            None => self.sessions.setting_value("career").await,
        };
        !val.is_some_and(|v| v.trim().eq_ignore_ascii_case("off"))
    }

    pub async fn call(&self, caller: &Caller, request: &Request, catalog: Option<&Catalog>) -> Outcome {
        let p = &request.params;
        if LEAGUE_METHODS.contains(&request.method.as_str()) && !self.career_enabled().await {
            return Outcome::error(INVALID_PARAMS, "Career is turned off on this server.");
        }
        match request.method.as_str() {
            // Home (3)
            "homeLayoutGet" => self.rpc_home_layout_get(caller).await,
            "homeLayoutSet" => self.rpc_home_layout_set(caller, p).await,
            "homeActivity" => self.rpc_home_activity(caller, p).await,
            // League (8)
            "leagueState" => self.rpc_league_state(caller).await,
            "leagueStart" => self.rpc_league_start(caller, p, catalog).await,
            "leagueSets" => self.rpc_league_sets(caller, p, catalog).await,
            "leagueOpen" => self.rpc_league_open(caller, p, catalog).await,
            "leagueDecks" => self.rpc_league_decks(caller, p, catalog).await,
            "leagueSaveDeck" => self.rpc_league_save_deck(caller, p, catalog).await,
            "leagueCraftMissing" => self.rpc_league_craft_missing(caller, p, catalog).await,
            "leagueDeleteDeck" => self.rpc_league_delete_deck(caller, p).await,
            // Ladder (7)
            "ladderState" => self.rpc_ladder_state(caller, p).await,
            "ladderOpponent" => self.rpc_ladder_opponent(caller, p).await,
            "ladderPlay" => self.rpc_ladder_play(caller, p, "open", catalog).await,
            "leaguePlay" => self.rpc_ladder_play(caller, p, "league", catalog).await,
            "ladderResult" => self.rpc_ladder_result(caller, p).await,
            "ladderGameDeck" => self.rpc_ladder_game_deck(caller, p).await,
            "ladderMythicStandings" => self.rpc_ladder_mythic_standings(caller, p).await,
            _ => Outcome::error(METHOD_NOT_FOUND, "Unknown home/league/ladder method"),
        }
    }

    fn cache_result(&self, table_id: &str, value: Value) {
        let mut map = self.results_cache.lock().unwrap();
        let mut order = self.results_order.lock().unwrap();
        if !map.contains_key(table_id) {
            order.push(table_id.to_string());
        }
        map.insert(table_id.to_string(), value);
        while order.len() > MAX_CACHED_RESULTS {
            let old = order.remove(0);
            map.remove(&old);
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
            let bot_id: String = r.try_get(2).unwrap_or_default();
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
                let opp = self
                    .roster
                    .bot(&bot_id)
                    .map(|b| b.display_name().to_string())
                    .unwrap_or_else(|| display_bot_name(&bot_id));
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
    // Career League (8)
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

    fn league_starters_for(&self, format: &str) -> Vec<Value> {
        let Some(cfg) = self.league_cfg.format(format) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for file in &cfg.starters {
            if let Ok(deck) = self.roster.load_career_starter(file) {
                let name = deck.get("name").and_then(Value::as_str).filter(|s| !s.is_empty()).unwrap_or(file);
                let cards = if format == "commander" || format == "brawl" {
                    deck_card_count(&deck, true)
                } else {
                    deck_card_count(&deck, false)
                };
                out.push(json!({
                    "id": file,
                    "name": name,
                    "colors": self.roster.colors_for_deck(file),
                    "cards": cards,
                }));
            }
        }
        out
    }

    async fn build_league_state(&self, user: &str) -> Value {
        let key = user.to_lowercase();
        let lpool = self.league_pool();
        self.ensure_league_tables(&lpool).await;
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
        let deck_counts_rows =
            sqlx::query("SELECT `format`, COUNT(*) FROM `league_decks` WHERE `user` = ? GROUP BY `format`")
                .bind(&key)
                .fetch_all(&lpool)
                .await
                .unwrap_or_default();
        let mut deck_counts: HashMap<String, i64> = HashMap::new();
        for r in deck_counts_rows {
            deck_counts.insert(r.try_get::<String, _>(0).unwrap_or_default(), r.try_get::<i64, _>(1).unwrap_or(0));
        }

        let configured_formats: Vec<(String, _)> = if !self.league_cfg.formats.is_empty() {
            self.league_cfg.formats.clone()
        } else {
            vec![("standard".into(), ladder_roster::LeagueFormatConfig { packs: 6, ..Default::default() })]
        };

        let format_views: Vec<Value> = configured_formats
            .iter()
            .map(|(f, cfg)| {
                let is_started = started_set.contains(f);
                let toks = tokens_map.get(f).copied().unwrap_or(0);
                let decks = deck_counts.get(f).copied().unwrap_or(0);
                let starters = if !is_started { Value::Array(self.league_starters_for(f)) } else { Value::Null };
                json!({
                    "format": f,
                    "started": is_started,
                    "tokens": toks,
                    "packTokens": toks,
                    "decks": decks,
                    "starters": starters,
                    "starterCount": cfg.required_starters(),
                    "startPacks": cfg.packs,
                    "mixed": cfg.mixed,
                })
            })
            .collect();
        let (coins, wc_common, wc_uncommon, wc_rare, wc_mythic, pack_tokens) = self.read_career_balances(user).await;
        json!({
            "formats": format_views,
            "first": started_set.is_empty(),
            "startWildcards": self.league_cfg.start_wildcards_json(),
            "coins": coins,
            "packTokens": pack_tokens,
            "packPrice": LEAGUE_PACK_PRICE,
            "wildcards": {
                "common": wc_common,
                "uncommon": wc_uncommon,
                "rare": wc_rare,
                "mythic": wc_mythic,
            },
        })
    }

    async fn rpc_league_state(&self, caller: &Caller) -> Outcome {
        if caller.user.is_none() {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        }
        Outcome::Result(self.build_league_state(caller.user.as_deref().unwrap()).await)
    }

    async fn rpc_league_start(&self, caller: &Caller, params: &[Value], catalog: Option<&Catalog>) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let key = user.to_lowercase();
        let format = params.first().and_then(Value::as_str).unwrap_or("standard").trim().to_lowercase();
        let Some(cfg) = self.league_cfg.format(&format).cloned() else {
            return Outcome::error(INVALID_PARAMS, format!("There is no League for {format}."));
        };
        let need = cfg.required_starters();
        let raw_starters: Vec<String> = params
            .get(1)
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(Value::as_str).map(|s| s.trim().to_string()).collect())
            .unwrap_or_default();
        let picked_set: HashSet<&str> = raw_starters.iter().map(String::as_str).collect();
        if picked_set.len() != need || !picked_set.iter().all(|id| cfg.starters.iter().any(|s| s == id)) {
            return Outcome::error(
                INVALID_PARAMS,
                format!("Pick {} of the {} starter decks.", if need == 1 { "one" } else { "two" }, cap_format(&format)),
            );
        }
        let ordered: Vec<String> = cfg.starters.iter().filter(|s| picked_set.contains(s.as_str())).cloned().collect();
        let mut loaded_decks = Vec::with_capacity(ordered.len());
        for sid in &ordered {
            match self.roster.load_career_starter(sid) {
                Ok(d) => loaded_decks.push((sid.clone(), d)),
                Err(_) => {
                    return Outcome::error(INVALID_PARAMS, format!("The starter deck {sid} can't be read right now."));
                }
            }
        }

        let lpool = self.league_pool();
        self.ensure_league_tables(&lpool).await;
        let has_career_pool = self.career_pool.read().unwrap().is_some();
        if has_career_pool && catalog.is_none() {
            return Outcome::error(INTERNAL_ERROR, "Card catalog is unavailable; cannot verify card rarity.");
        }
        if has_career_pool {
            self.ensure_career_aux_tables(&lpool).await;
        }
        let now = now_ms();
        let existing_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM `league` WHERE `user` = ?")
            .bind(&key)
            .fetch_one(&lpool)
            .await
            .unwrap_or(0);
        let first = existing_count == 0;
        let inserted =
            sqlx::query("INSERT OR IGNORE INTO `league` (`user`, `format`, `started`, `starters`) VALUES (?, ?, ?, ?)")
                .bind(&key)
                .bind(&format)
                .bind(now)
                .bind(ordered.join(","))
                .execute(&lpool)
                .await
                .map(|r| r.rows_affected() == 1)
                .unwrap_or(false);
        if !inserted {
            return Outcome::error(INVALID_PARAMS, format!("You already started the {} League.", cap_format(&format)));
        }

        if has_career_pool {
            let _ = sqlx::query(
                "INSERT OR IGNORE INTO `profile` (`user`, `created`, `starter`, `coins`) VALUES (?, ?, '', 0)",
            )
            .bind(&key)
            .bind(now)
            .execute(&lpool)
            .await;

            // Add non-basic starter cards into career.db `cards` (capped at PLAYSET = 4 per name).
            for (_, deck) in &loaded_decks {
                let needs = collect_deck_card_needs(deck);
                for (name, (qty, set_code, card_number)) in needs {
                    if is_basic_land_name(&name) {
                        continue;
                    }
                    let (rarity, cat_sc, cat_cn) = match normalize_rarity(&name, catalog, &set_code, &card_number).await
                    {
                        Ok(resolved) => resolved,
                        Err(err) => {
                            tracing::warn!(card = %name, "{err}");
                            continue;
                        }
                    };
                    if rarity == "land" {
                        continue;
                    }
                    let owned: i64 = sqlx::query_scalar(
                        "SELECT COALESCE(SUM(`count`), 0) FROM `cards` WHERE `user` = ? AND LOWER(`name`) = LOWER(?)",
                    )
                    .bind(&key)
                    .bind(&name)
                    .fetch_one(&lpool)
                    .await
                    .unwrap_or(0);
                    let add = qty.min((PLAYSET - owned).max(0));
                    if add > 0 {
                        let sc = if !cat_sc.is_empty() {
                            cat_sc
                        } else if !set_code.is_empty() {
                            set_code
                        } else {
                            "FDN".to_string()
                        };
                        let cn = if !cat_cn.is_empty() {
                            cat_cn
                        } else if !card_number.is_empty() {
                            card_number
                        } else {
                            name.clone()
                        };
                        let _ = sqlx::query(
                            "INSERT INTO `cards` (`user`, `set_code`, `card_number`, `name`, `rarity`, `count`) \
                             VALUES (?, ?, ?, ?, ?, ?) \
                             ON CONFLICT(`user`, `set_code`, `card_number`) DO UPDATE SET `count` = `count` + excluded.`count`",
                        )
                        .bind(&key)
                        .bind(&sc)
                        .bind(&cn)
                        .bind(&name)
                        .bind(&rarity)
                        .bind(add)
                        .execute(&lpool)
                        .await;
                    }
                }
            }
        }

        let _ = sqlx::query(
            "INSERT INTO `league_tokens` (`user`, `format`, `tokens`) VALUES (?, ?, ?) \
             ON CONFLICT(`user`, `format`) DO UPDATE SET `tokens` = `tokens` + excluded.`tokens`",
        )
        .bind(&key)
        .bind(&format)
        .bind(cfg.packs)
        .execute(&lpool)
        .await;

        let granted_wc = if first && has_career_pool {
            let wc_c = self.league_cfg.start_wildcards.get("common").copied().unwrap_or(0);
            let wc_u = self.league_cfg.start_wildcards.get("uncommon").copied().unwrap_or(0);
            let wc_r = self.league_cfg.start_wildcards.get("rare").copied().unwrap_or(0);
            let wc_m = self.league_cfg.start_wildcards.get("mythic").copied().unwrap_or(0);
            let _ = sqlx::query(
                "UPDATE `profile` SET `wc_common` = `wc_common` + ?, `wc_uncommon` = `wc_uncommon` + ?, \
                 `wc_rare` = `wc_rare` + ?, `wc_mythic` = `wc_mythic` + ? WHERE `user` = ?",
            )
            .bind(wc_c)
            .bind(wc_u)
            .bind(wc_r)
            .bind(wc_m)
            .bind(&key)
            .execute(&lpool)
            .await;
            self.league_cfg.start_wildcards_json()
        } else {
            Value::Null
        };

        for (_, mut deck) in loaded_decks {
            let id = uuid::Uuid::new_v4().to_string();
            let raw_name = deck.get("name").and_then(Value::as_str).unwrap_or("");
            let name = clip_name(raw_name, &format!("{} starter", cap_format(&format)));
            if let Some(obj) = deck.as_object_mut() {
                obj.insert("name".into(), json!(name));
            }
            let _ = sqlx::query(
                "INSERT INTO `league_decks` (`user`, `id`, `name`, `format`, `deck`, `updated`) \
                 VALUES (?, ?, ?, ?, ?, ?)",
            )
            .bind(&key)
            .bind(&id)
            .bind(&name)
            .bind(&format)
            .bind(deck.to_string())
            .bind(now)
            .execute(&lpool)
            .await;
        }

        let decks = self.list_league_decks(user, Some(&format), catalog).await;
        let state = self.build_league_state(user).await;
        Outcome::Result(json!({
            "format": format,
            "decks": decks,
            "packs": cfg.packs,
            "packTokens": cfg.packs,
            "wildcards": granted_wc,
            "state": state,
        }))
    }

    async fn league_sets_for(&self, format: &str, catalog: Option<&Catalog>) -> Vec<Value> {
        let cfg = self.league_cfg.format(format);
        let eternal_commander = format == "commander";
        let mut priority = Vec::new();
        let mut sets = Vec::new();
        if let Some(cat) = catalog {
            let legal_codes: HashSet<String> = if eternal_commander {
                HashSet::new()
            } else {
                cat.format_set_codes(format_to_deck_type(format)).iter().map(|s| s.to_ascii_uppercase()).collect()
            };
            let all_sets = eternal_commander || legal_codes.is_empty();
            for s in cat.shop_sets(now_ms()).await {
                if !all_sets && !legal_codes.contains(&s.set_code.to_ascii_uppercase()) {
                    continue;
                }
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
        if cfg.is_some_and(|c| c.mixed) && priority.len() > 1 {
            let first_cover = priority[0].get("cover").cloned();
            let mut mixed = json!({
                "setCode": LEAGUE_MIXED,
                "code": LEAGUE_MIXED,
                "name": format!("{} pack", cap_format(format)),
            });
            if let Some(c) = first_cover {
                mixed["cover"] = c;
            }
            priority.insert(0, mixed);
        }
        priority
    }

    async fn rpc_league_sets(&self, caller: &Caller, params: &[Value], catalog: Option<&Catalog>) -> Outcome {
        if caller.user.is_none() {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        }
        let format = params.first().and_then(Value::as_str).unwrap_or("standard").trim().to_lowercase();
        if self.league_cfg.format(&format).is_none() {
            return Outcome::error(INVALID_PARAMS, format!("There is no League for {format}."));
        }
        Outcome::Result(Value::Array(self.league_sets_for(&format, catalog).await))
    }

    async fn rpc_league_open(&self, caller: &Caller, params: &[Value], catalog: Option<&Catalog>) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let key = user.to_lowercase();
        let format = params.first().and_then(Value::as_str).unwrap_or("standard").trim().to_lowercase();
        if self.league_cfg.format(&format).is_none() {
            return Outcome::error(INVALID_PARAMS, format!("There is no League for {format}."));
        }
        let requested_set = params.get(1).and_then(Value::as_str).unwrap_or("").trim();
        let lpool = self.league_pool();
        self.ensure_league_tables(&lpool).await;
        let has_career = self.career_pool.read().unwrap().is_some();
        if has_career {
            self.ensure_career_aux_tables(&lpool).await;
        }
        let started: Option<String> =
            sqlx::query_scalar("SELECT `format` FROM `league` WHERE `user` = ? AND `format` = ?")
                .bind(&key)
                .bind(&format)
                .fetch_optional(&lpool)
                .await
                .ok()
                .flatten();
        if started.is_none() {
            return Outcome::error(INVALID_PARAMS, format!("Start the {} League first.", cap_format(&format)));
        }

        let sets = self.league_sets_for(&format, catalog).await;
        let real_sets: Vec<String> = sets
            .iter()
            .filter_map(|s| s.get("setCode").and_then(Value::as_str))
            .filter(|code| *code != LEAGUE_MIXED)
            .map(str::to_string)
            .collect();
        let chosen_code = if requested_set == LEAGUE_MIXED
            && sets.iter().any(|s| s.get("setCode").and_then(Value::as_str) == Some(LEAGUE_MIXED))
        {
            real_sets[ladder_roster::random_index(real_sets.len())].clone()
        } else if real_sets.iter().any(|c| c.eq_ignore_ascii_case(requested_set)) {
            real_sets
                .iter()
                .find(|c| c.eq_ignore_ascii_case(requested_set))
                .cloned()
                .unwrap_or_else(|| requested_set.to_string())
        } else if catalog.is_none() && !requested_set.is_empty() {
            requested_set.to_string()
        } else {
            return Outcome::error(
                INVALID_PARAMS,
                format!("The {} League has no packs of {requested_set}.", cap_format(&format)),
            );
        };

        // Payment order: league token -> career pack_tokens -> 100 coins
        let league_tokens: i64 =
            sqlx::query_scalar("SELECT `tokens` FROM `league_tokens` WHERE `user` = ? AND `format` = ?")
                .bind(&key)
                .bind(&format)
                .fetch_optional(&lpool)
                .await
                .ok()
                .flatten()
                .unwrap_or(0);
        let (coins, _, _, _, _, pack_tokens) = self.read_career_balances(user).await;
        let paid_with = if league_tokens > 0 {
            let updated = sqlx::query(
                "UPDATE `league_tokens` SET `tokens` = `tokens` - 1 WHERE `user` = ? AND `format` = ? AND `tokens` > 0",
            )
            .bind(&key)
            .bind(&format)
            .execute(&lpool)
            .await
            .map(|r| r.rows_affected())
            .unwrap_or(0);
            if updated != 1 {
                return Outcome::error(
                    INVALID_PARAMS,
                    format!("A pack costs {LEAGUE_PACK_PRICE} coins, or a pack token."),
                );
            }
            "league"
        } else if has_career && pack_tokens > 0 {
            let updated = sqlx::query(
                "UPDATE `profile` SET `pack_tokens` = `pack_tokens` - 1 WHERE `user` = ? AND `pack_tokens` > 0",
            )
            .bind(&key)
            .execute(&lpool)
            .await
            .map(|r| r.rows_affected())
            .unwrap_or(0);
            if updated != 1 {
                return Outcome::error(
                    INVALID_PARAMS,
                    format!("A pack costs {LEAGUE_PACK_PRICE} coins, or a pack token."),
                );
            }
            "career"
        } else if has_career && coins >= LEAGUE_PACK_PRICE {
            let updated = sqlx::query("UPDATE `profile` SET `coins` = `coins` - ? WHERE `user` = ? AND `coins` >= ?")
                .bind(LEAGUE_PACK_PRICE)
                .bind(&key)
                .bind(LEAGUE_PACK_PRICE)
                .execute(&lpool)
                .await
                .map(|r| r.rows_affected())
                .unwrap_or(0);
            if updated != 1 {
                return Outcome::error(
                    INVALID_PARAMS,
                    format!("A pack costs {LEAGUE_PACK_PRICE} coins, or a pack token."),
                );
            }
            "coins"
        } else {
            return Outcome::error(INVALID_PARAMS, format!("A pack costs {LEAGUE_PACK_PRICE} coins, or a pack token."));
        };

        let mut cards_json = Vec::new();
        if let Some(cat) = catalog {
            if let Ok((info, pool)) = cat.booster_pool(&chosen_code).await {
                let mut rng = SeededRng::new((now_ms() as u64) ^ (uuid::Uuid::new_v4().as_u128() as u64));
                let pack = generate_booster(&info, &pool, &mut rng);
                for c in pack {
                    let rarity = if is_basic_land_name(&c.name) {
                        "land".to_string()
                    } else if let Some(mapped) = map_catalog_rarity(&c.rarity) {
                        mapped.to_string()
                    } else {
                        tracing::warn!(card = %c.name, raw_rarity = %c.rarity, "leagueOpen: skipping card with unknown rarity");
                        continue;
                    };
                    let mut obj = json!({
                        "name": c.name,
                        "setCode": c.set_code,
                        "cardNumber": c.card_number,
                        "rarity": rarity,
                    });
                    if has_career && rarity != "land" {
                        let owned: i64 = sqlx::query_scalar(
                            "SELECT COALESCE(SUM(`count`), 0) FROM `cards` WHERE `user` = ? AND LOWER(`name`) = LOWER(?)",
                        )
                        .bind(&key)
                        .bind(&c.name)
                        .fetch_one(&lpool)
                        .await
                        .unwrap_or(0);
                        if owned >= PLAYSET {
                            match rarity.as_str() {
                                "common" => {
                                    let _ = sqlx::query("UPDATE `profile` SET `coins` = `coins` + 5 WHERE `user` = ?")
                                        .bind(&key)
                                        .execute(&lpool)
                                        .await;
                                    obj["convertedTo"] = json!("coins");
                                }
                                "uncommon" => {
                                    let _ = sqlx::query("UPDATE `profile` SET `coins` = `coins` + 10 WHERE `user` = ?")
                                        .bind(&key)
                                        .execute(&lpool)
                                        .await;
                                    obj["convertedTo"] = json!("coins");
                                }
                                "mythic" => {
                                    let _ = sqlx::query(
                                        "UPDATE `profile` SET `wc_mythic` = `wc_mythic` + 1 WHERE `user` = ?",
                                    )
                                    .bind(&key)
                                    .execute(&lpool)
                                    .await;
                                    obj["convertedTo"] = json!("wildcard");
                                }
                                _ => {
                                    let _ =
                                        sqlx::query("UPDATE `profile` SET `wc_rare` = `wc_rare` + 1 WHERE `user` = ?")
                                            .bind(&key)
                                            .execute(&lpool)
                                            .await;
                                    obj["convertedTo"] = json!("wildcard");
                                }
                            }
                        } else {
                            let _ = sqlx::query(
                                "INSERT INTO `cards` (`user`, `set_code`, `card_number`, `name`, `rarity`, `count`) \
                                 VALUES (?, ?, ?, ?, ?, 1) \
                                 ON CONFLICT(`user`, `set_code`, `card_number`) DO UPDATE SET `count` = `count` + 1",
                            )
                            .bind(&key)
                            .bind(&c.set_code)
                            .bind(&c.card_number)
                            .bind(&c.name)
                            .bind(&rarity)
                            .execute(&lpool)
                            .await;
                        }
                    }
                    cards_json.push(obj);
                }
            }
        }

        let mut wildcard_awarded: Option<&'static str> = None;
        if has_career {
            for stat in ["packs_opened", LEAGUE_PACKS_STAT] {
                let _ = sqlx::query(
                    "INSERT INTO `stats` (`user`, `counter`, `value`) VALUES (?, ?, 1) \
                     ON CONFLICT(`user`, `counter`) DO UPDATE SET `value` = `value` + 1",
                )
                .bind(&key)
                .bind(stat)
                .execute(&lpool)
                .await;
            }
            let total_league_packs: i64 =
                sqlx::query_scalar("SELECT `value` FROM `stats` WHERE `user` = ? AND `counter` = ?")
                    .bind(&key)
                    .bind(LEAGUE_PACKS_STAT)
                    .fetch_optional(&lpool)
                    .await
                    .ok()
                    .flatten()
                    .unwrap_or(0);
            wildcard_awarded = self.league_cfg.track_wildcard(total_league_packs);
            if let Some(wc) = wildcard_awarded {
                let col = if wc == "mythic" { "wc_mythic" } else { "wc_rare" };
                let q = format!("UPDATE `profile` SET `{col}` = `{col}` + 1 WHERE `user` = ?");
                let _ = sqlx::query(&q).bind(&key).execute(&lpool).await;
            }
        }

        let tokens_left: i64 =
            sqlx::query_scalar("SELECT `tokens` FROM `league_tokens` WHERE `user` = ? AND `format` = ?")
                .bind(&key)
                .bind(&format)
                .fetch_optional(&lpool)
                .await
                .ok()
                .flatten()
                .unwrap_or(0);
        let (c2, wc_c, wc_u, wc_r, wc_m, pt2) = self.read_career_balances(user).await;
        Outcome::Result(json!({
            "format": format,
            "setCode": chosen_code,
            "cards": cards_json,
            "tokens": tokens_left,
            "paidWith": paid_with,
            "wildcard": wildcard_awarded,
            "profile": {
                "coins": c2,
                "packTokens": pt2,
                "wildcards": {"common": wc_c, "uncommon": wc_u, "rare": wc_r, "mythic": wc_m},
            },
        }))
    }

    async fn rpc_league_decks(&self, caller: &Caller, params: &[Value], catalog: Option<&Catalog>) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let format = params.first().and_then(Value::as_str).filter(|s| !s.is_empty());
        Outcome::Result(Value::Array(self.list_league_decks(user, format, catalog).await))
    }

    async fn rpc_league_save_deck(&self, caller: &Caller, params: &[Value], catalog: Option<&Catalog>) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let key = user.to_lowercase();
        let lpool = self.league_pool();
        self.ensure_league_tables(&lpool).await;
        let requested_id = params.first().and_then(Value::as_str).map(str::trim).unwrap_or("");
        let id = if requested_id.is_empty() {
            let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM `league_decks` WHERE `user` = ?")
                .bind(&key)
                .fetch_one(&lpool)
                .await
                .unwrap_or(0);
            if count as usize >= LEAGUE_MAX_DECKS {
                return Outcome::error(
                    INVALID_PARAMS,
                    format!("You can keep {LEAGUE_MAX_DECKS} League decks; delete one first."),
                );
            }
            uuid::Uuid::new_v4().to_string()
        } else {
            requested_id.to_string()
        };
        let format = params.get(2).and_then(Value::as_str).unwrap_or("standard").trim().to_lowercase();
        if self.league_cfg.format(&format).is_none() {
            return Outcome::error(INVALID_PARAMS, format!("There is no League for {format}."));
        }
        let raw_name = params.get(1).and_then(Value::as_str).unwrap_or("");
        let name = clip_name(raw_name, &format!("{} deck", cap_format(&format)));
        let mut deck = params.get(3).cloned().unwrap_or_else(|| json!({"cards": [], "sideboard": []}));
        if let Some(obj) = deck.as_object_mut() {
            obj.insert("name".into(), json!(name));
        }
        let now = now_ms();
        let _ = sqlx::query(
            "INSERT OR REPLACE INTO `league_decks` (`user`, `id`, `name`, `format`, `deck`, `updated`) \
             VALUES (?, ?, ?, ?, ?, ?)",
        )
        .bind(&key)
        .bind(&id)
        .bind(&name)
        .bind(&format)
        .bind(deck.to_string())
        .bind(now)
        .execute(&lpool)
        .await;
        Outcome::Result(self.league_deck_view(user, &id, &name, &format, &deck, now, catalog).await)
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
            self.ensure_career_aux_tables(&pool).await;
            let owned = self.read_owned_map(&pool, &key).await;
            let wanted = collect_deck_card_needs(&deck_val);
            let mut missing: Vec<(String, String, String, String, i64)> = Vec::new();
            for (name, (qty, set_code, card_number)) in wanted {
                if is_basic_land_name(&name) {
                    continue;
                }
                let have = owned.get(&name.to_lowercase()).copied().unwrap_or(0);
                let need = (qty.min(PLAYSET) - have).max(0);
                if need > 0 {
                    let (rarity, cat_sc, cat_cn) = match normalize_rarity(&name, catalog, &set_code, &card_number).await
                    {
                        Ok(resolved) => resolved,
                        Err(msg) => {
                            let code = if catalog.is_none() { INTERNAL_ERROR } else { INVALID_PARAMS };
                            return Outcome::error(code, msg);
                        }
                    };
                    if rarity == "land" {
                        continue;
                    }
                    let sc = if !cat_sc.is_empty() {
                        cat_sc
                    } else if !set_code.is_empty() {
                        set_code
                    } else {
                        "FDN".into()
                    };
                    let cn = if !cat_cn.is_empty() {
                        cat_cn
                    } else if !card_number.is_empty() {
                        card_number
                    } else {
                        name.clone()
                    };
                    missing.push((name, sc, cn, rarity, need));
                }
            }

            if !missing.is_empty() {
                let (coins, wc_common, wc_uncommon, wc_rare, wc_mythic, _) = self.read_career_balances(user).await;
                let mut need_c = 0i64;
                let mut need_u = 0i64;
                let mut need_r = 0i64;
                let mut need_m = 0i64;
                for (name, _, _, rarity, count) in &missing {
                    match rarity.as_str() {
                        "mythic" => need_m += *count,
                        "rare" => need_r += *count,
                        "uncommon" => need_u += *count,
                        "common" => need_c += *count,
                        _ => {
                            return Outcome::error(
                                INVALID_PARAMS,
                                format!("Card '{name}' has an unrecognized rarity."),
                            );
                        }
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
                let _ = sqlx::query(
                    "INSERT INTO `stats` (`user`, `counter`, `value`) VALUES (?, 'cards_crafted', ?) \
                     ON CONFLICT(`user`, `counter`) DO UPDATE SET `value` = `value` + excluded.`value`",
                )
                .bind(&key)
                .bind(crafted_total)
                .execute(&mut *tx)
                .await;
                if tx.commit().await.is_err() {
                    return Outcome::error(INTERNAL_ERROR, "Could not commit crafted cards");
                }
            }
        }

        let mut view = self.league_deck_view(user, &deck_id, &deck_name, &format, &deck_val, updated_at, catalog).await;
        let (coins, wc_common, wc_uncommon, wc_rare, wc_mythic, _) = self.read_career_balances(user).await;
        if let Some(obj) = view.as_object_mut() {
            obj.insert("crafted".into(), json!(crafted_total));
            obj.insert("coins".into(), json!(coins));
            obj.insert(
                "wildcards".into(),
                json!({
                    "common": wc_common,
                    "uncommon": wc_uncommon,
                    "rare": wc_rare,
                    "mythic": wc_mythic,
                }),
            );
        }
        Outcome::Result(view)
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

    async fn read_owned_map(&self, pool: &SqlitePool, user_key: &str) -> HashMap<String, i64> {
        let rows =
            sqlx::query("SELECT LOWER(`name`), SUM(`count`) FROM `cards` WHERE `user` = ? GROUP BY LOWER(`name`)")
                .bind(user_key)
                .fetch_all(pool)
                .await
                .unwrap_or_default();
        let mut owned = HashMap::with_capacity(rows.len());
        for r in rows {
            let name: String = r.try_get(0).unwrap_or_default();
            let count: i64 = r.try_get(1).unwrap_or(0);
            owned.insert(name, count);
        }
        owned
    }

    #[allow(clippy::too_many_arguments)]
    async fn league_deck_view(
        &self,
        user: &str,
        id: &str,
        name: &str,
        format: &str,
        deck: &Value,
        updated: i64,
        catalog: Option<&Catalog>,
    ) -> Value {
        let key = user.to_lowercase();
        let cards_count = if format == "commander" || format == "brawl" {
            deck_card_count(deck, true)
        } else {
            deck_card_count(deck, false)
        };
        let mut missing_list: Vec<String> = Vec::new();
        let mut need_c = 0i64;
        let mut need_u = 0i64;
        let mut need_r = 0i64;
        let mut need_m = 0i64;
        let mut copies = 0i64;
        let mut unknown: Vec<String> = Vec::new();

        let career_pool = self.career_pool.read().unwrap().clone();
        if let Some(pool) = career_pool {
            self.ensure_career_aux_tables(&pool).await;
            let owned = self.read_owned_map(&pool, &key).await;
            let wanted = collect_deck_card_needs(deck);
            let mut entries: Vec<(String, i64, String, String)> =
                wanted.into_iter().map(|(n, (q, sc, cn))| (n, q, sc, cn)).collect();
            entries.sort_by(|a, b| a.0.cmp(&b.0));
            for (cname, qty, sc, cn) in entries {
                if is_basic_land_name(&cname) {
                    continue;
                }
                let have = owned.get(&cname.to_lowercase()).copied().unwrap_or(0);
                let lacking = (qty.min(PLAYSET) - have).max(0);
                if lacking > 0 {
                    missing_list.push(format!("{cname}: {qty} in the deck, {have} owned"));
                    match normalize_rarity(&cname, catalog, &sc, &cn).await {
                        Ok((rarity, _, _)) => {
                            if rarity != "land" {
                                copies += lacking;
                                match rarity.as_str() {
                                    "mythic" => need_m += lacking,
                                    "rare" => need_r += lacking,
                                    "uncommon" => need_u += lacking,
                                    "common" => need_c += lacking,
                                    _ => unknown.push(cname),
                                }
                            }
                        }
                        Err(_) => {
                            unknown.push(cname);
                        }
                    }
                }
            }
        }
        let (coins, wc_common, wc_uncommon, wc_rare, wc_mythic, _) = self.read_career_balances(user).await;
        let spend_c = need_c.min(wc_common);
        let spend_u = need_u.min(wc_uncommon);
        let craft_coins = (need_c - spend_c) * 25 + (need_u - spend_u) * 50;
        let affordable = unknown.is_empty() && need_r <= wc_rare && need_m <= wc_mythic && craft_coins <= coins;

        let illegal = if let Some(cat) = catalog {
            deck_legality_problems(cat, format_to_deck_type(format), deck).await
        } else {
            Vec::new()
        };
        let valid = missing_list.is_empty() && illegal.is_empty();
        json!({
            "id": id,
            "name": name,
            "format": format,
            "deck": deck,
            "cards": cards_count,
            "valid": valid,
            "missing": missing_list,
            "illegal": illegal,
            "errors": illegal,
            "craft": {
                "copies": copies,
                "common": spend_c,
                "uncommon": spend_u,
                "rare": need_r,
                "mythic": need_m,
                "coins": craft_coins,
                "affordable": affordable,
                "unknown": unknown,
            },
            "updated": updated,
            "updatedAt": updated,
        })
    }

    async fn list_league_decks(&self, user: &str, format: Option<&str>, catalog: Option<&Catalog>) -> Vec<Value> {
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
        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            let id: String = r.try_get(0).unwrap_or_default();
            let name: String = r.try_get(1).unwrap_or_default();
            let fmt: String = r.try_get(2).unwrap_or_default();
            let deck_raw: String = r.try_get(3).unwrap_or_else(|_| "{}".into());
            let upd: i64 = r.try_get(4).unwrap_or(0);
            let deck: Value = serde_json::from_str(&deck_raw).unwrap_or_else(|_| json!({}));
            out.push(self.league_deck_view(user, &id, &name, &fmt, &deck, upd, catalog).await);
        }
        out
    }

    // -------------------------------------------------------------------------
    // Ratings & Matchmaking Helpers
    // -------------------------------------------------------------------------

    async fn player_rating(&self, user_key: &str, format: &str, queue: &str, now: i64) -> GlickoRating {
        let subj = format!("user:{user_key}");
        let row = sqlx::query(
            "SELECT `rating`, `rd`, `volatility`, `updated` FROM `ladder_rating` \
             WHERE `subject` = ? AND `format` = ? AND `queue` = ?",
        )
        .bind(&subj)
        .bind(format)
        .bind(queue)
        .fetch_optional(&self.pool)
        .await
        .ok()
        .flatten();
        match row {
            Some(r) => {
                let rating = GlickoRating {
                    rating: r.try_get::<f64, _>(0).unwrap_or(start_rating_for(queue)),
                    rd: r.try_get::<f64, _>(1).unwrap_or(MAX_RD),
                    volatility: r.try_get::<f64, _>(2).unwrap_or(START_VOLATILITY),
                };
                let updated: i64 = r.try_get(3).unwrap_or(now);
                let idle_periods = ((now - updated) / DAY_MS).max(0);
                glicko2_idle(rating, idle_periods, PLAYER_MIN_RD)
            }
            None => GlickoRating { rating: start_rating_for(queue), rd: MAX_RD, volatility: START_VOLATILITY },
        }
    }

    async fn bot_ratings_map(&self, format: &str, queue: &str) -> HashMap<String, GlickoRating> {
        let rows = sqlx::query(
            "SELECT `subject`, `rating`, `rd`, `volatility` FROM `ladder_rating` \
             WHERE `format` = ? AND `queue` = ? AND `subject` LIKE 'bot:%'",
        )
        .bind(format)
        .bind(queue)
        .fetch_all(&self.pool)
        .await
        .unwrap_or_default();
        let mut map = HashMap::with_capacity(rows.len());
        for r in rows {
            let subj: String = r.try_get(0).unwrap_or_default();
            if let Some(id) = subj.strip_prefix("bot:") {
                map.insert(
                    id.to_string(),
                    GlickoRating {
                        rating: r.try_get::<f64, _>(1).unwrap_or(START_OPEN),
                        rd: r.try_get::<f64, _>(2).unwrap_or(MAX_RD),
                        volatility: r.try_get::<f64, _>(3).unwrap_or(START_VOLATILITY),
                    },
                );
            }
        }
        map
    }

    async fn bot_rating(&self, bot: &LadderBot, queue: &str) -> GlickoRating {
        let subj = format!("bot:{}", bot.id);
        let row = sqlx::query(
            "SELECT `rating`, `rd`, `volatility` FROM `ladder_rating` \
             WHERE `subject` = ? AND `format` = ? AND `queue` = ?",
        )
        .bind(&subj)
        .bind(&bot.format)
        .bind(queue)
        .fetch_optional(&self.pool)
        .await
        .ok()
        .flatten();
        match row {
            Some(r) => GlickoRating {
                rating: r.try_get::<f64, _>(0).unwrap_or_else(|_| bot.start_rating().rating),
                rd: r.try_get::<f64, _>(1).unwrap_or_else(|_| bot.start_rating().rd),
                volatility: r.try_get::<f64, _>(2).unwrap_or(START_VOLATILITY),
            },
            None => bot.start_rating(),
        }
    }

    async fn standing_step(&self, user_key: &str, format: &str, queue: &str, season: i64) -> i64 {
        sqlx::query_scalar(
            "SELECT `step` FROM `ladder_standing` \
             WHERE `user` = ? AND `format` = ? AND `queue` = ? AND `season` = ?",
        )
        .bind(user_key)
        .bind(format)
        .bind(queue)
        .bind(season)
        .fetch_optional(&self.pool)
        .await
        .ok()
        .flatten()
        .unwrap_or(0)
    }

    async fn recent_finished_games(&self, user_key: &str, format: &str, queue: &str, limit: i64) -> Vec<RecentGame> {
        let rows = sqlx::query(
            "SELECT `bot`, `bot_deck`, `bot_archetype`, `status` FROM `ladder_games` \
             WHERE `user` = ? AND `format` = ? AND `queue` = ? \
             AND `status` IN ('won', 'lost', 'drew', 'draw') \
             ORDER BY `started` DESC LIMIT ?",
        )
        .bind(user_key)
        .bind(format)
        .bind(queue)
        .bind(limit)
        .fetch_all(&self.pool)
        .await
        .unwrap_or_default();
        rows.into_iter()
            .map(|r| RecentGame {
                bot: r.try_get(0).unwrap_or_default(),
                bot_deck: r.try_get(1).ok().flatten(),
                bot_archetype: r.try_get(2).ok().flatten(),
                status: r.try_get(3).unwrap_or_default(),
            })
            .collect()
    }

    async fn pick_bot(&self, user_key: &str, format: &str, queue: &str, now: i64) -> Option<LadderBot> {
        if !self.roster.is_loaded() {
            return None;
        }
        if let Some(picked_id) = sqlx::query_scalar::<_, String>(
            "SELECT `bot_id` FROM `ladder_picks` WHERE `user` = ? AND `format` = ? AND `queue` = ?",
        )
        .bind(user_key)
        .bind(format)
        .bind(queue)
        .fetch_optional(&self.pool)
        .await
        .ok()
        .flatten()
        {
            if let Some(kept) = self.roster.bot(&picked_id) {
                if kept.format == format && kept.plays(queue) {
                    return Some(kept.clone());
                }
            }
            let _ = sqlx::query("DELETE FROM `ladder_picks` WHERE `user` = ? AND `format` = ? AND `queue` = ?")
                .bind(user_key)
                .bind(format)
                .bind(queue)
                .execute(&self.pool)
                .await;
        }

        let season = self.active_season(now).await;
        let step = self.standing_step(user_key, format, queue, season).await;
        let rank_idx = (step / RANK_STEPS).clamp(0, 5);
        let player_rating = self.player_rating(user_key, format, queue, now).await;
        let bot_ratings = self.bot_ratings_map(format, queue).await;
        let recent = self.recent_finished_games(user_key, format, queue, HISTORY_LIMIT as i64).await;
        let picked = pick_opponent(&self.roster, format, queue, player_rating.rating, rank_idx, &recent, &bot_ratings)?;
        let _ = sqlx::query(
            "INSERT OR REPLACE INTO `ladder_picks` (`user`, `format`, `queue`, `bot_id`, `picked_at`) \
             VALUES (?, ?, ?, ?, ?)",
        )
        .bind(user_key)
        .bind(format)
        .bind(queue)
        .bind(&picked.id)
        .bind(now)
        .execute(&self.pool)
        .await;
        Some(picked.clone())
    }

    async fn pick_pod_bots(&self, user_key: &str, format: &str, queue: &str, now: i64) -> Vec<LadderBot> {
        let Some(primary) = self.pick_bot(user_key, format, queue, now).await else {
            return Vec::new();
        };
        let season = self.active_season(now).await;
        let step = self.standing_step(user_key, format, queue, season).await;
        let rank_idx = (step / RANK_STEPS).clamp(0, 5);
        let player_rating = self.player_rating(user_key, format, queue, now).await;
        let bot_ratings = self.bot_ratings_map(format, queue).await;
        let Some(primary_ref) = self.roster.bot(&primary.id) else {
            return vec![primary];
        };
        pick_pod(&self.roster, format, queue, primary_ref, player_rating.rating, rank_idx, &bot_ratings)
            .into_iter()
            .cloned()
            .collect()
    }

    async fn clear_pick(&self, user_key: &str, format: &str, queue: &str) {
        let _ = sqlx::query("DELETE FROM `ladder_picks` WHERE `user` = ? AND `format` = ? AND `queue` = ?")
            .bind(user_key)
            .bind(format)
            .bind(queue)
            .execute(&self.pool)
            .await;
    }

    async fn restore_pick(&self, user_key: &str, format: &str, queue: &str, bot_id: &str, now: i64) {
        let _ = sqlx::query(
            "INSERT OR REPLACE INTO `ladder_picks` (`user`, `format`, `queue`, `bot_id`, `picked_at`) \
             VALUES (?, ?, ?, ?, ?)",
        )
        .bind(user_key)
        .bind(format)
        .bind(queue)
        .bind(bot_id)
        .bind(now)
        .execute(&self.pool)
        .await;
    }

    async fn active_ranked_game(&self, user_key: &str, now: i64) -> (Option<String>, Option<String>) {
        if let Some(active) = sqlx::query(
            "SELECT `id` FROM `ladder_games` WHERE `user` = ? AND `status` = 'playing' ORDER BY `started` DESC LIMIT 1",
        )
        .bind(user_key)
        .fetch_optional(&self.pool)
        .await
        .ok()
        .flatten()
        {
            let tid: String = active.try_get(0).unwrap_or_default();
            if !tid.is_empty() {
                if let Some(table) = self.lobby.table_by_id(&tid) {
                    if table
                        .seats
                        .iter()
                        .any(|s| s.player_name.as_deref().is_some_and(|n| n.eq_ignore_ascii_case(user_key)))
                    {
                        return (Some(tid), table.game_id.clone());
                    }
                } else if let Some(table) = self.lobby.table_for_game(&tid) {
                    if table
                        .seats
                        .iter()
                        .any(|s| s.player_name.as_deref().is_some_and(|n| n.eq_ignore_ascii_case(user_key)))
                    {
                        return (Some(table.table_id), Some(tid));
                    }
                }
                let _ = sqlx::query(
                    "UPDATE `ladder_games` SET `status` = 'void', `ended` = ? WHERE `id` = ? AND `status` = 'playing'",
                )
                .bind(now)
                .bind(&tid)
                .execute(&self.pool)
                .await;
            }
        }
        (None, None)
    }

    // -------------------------------------------------------------------------
    // Ladder (7) + Glicko-2
    // -------------------------------------------------------------------------

    async fn rpc_ladder_state(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let key = user.to_lowercase();
        let format = params.first().and_then(Value::as_str).unwrap_or("standard").trim().to_lowercase();
        let queue = params.get(1).and_then(Value::as_str).unwrap_or("open").trim().to_lowercase();
        let now = self.now();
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
        let player_rating = if format != "limited" {
            self.player_rating(&key, &format, &queue, now).await
        } else {
            GlickoRating { rating: start_rating_for(&queue), rd: MAX_RD, volatility: START_VOLATILITY }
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

        // Seasonal analytics: deckStats, archetypeStats, contracts, fieldMeta
        let season_games = sqlx::query(
            "SELECT `bot`, `deck`, `bot_archetype`, `status`, `game_score` FROM `ladder_games` \
             WHERE `user` = ? AND `format` = ? AND `queue` = ? AND `season` = ? \
             AND `status` IN ('won', 'lost', 'drew', 'draw') ORDER BY `started` DESC",
        )
        .bind(&key)
        .bind(&format)
        .bind(&queue)
        .bind(season)
        .fetch_all(&self.pool)
        .await
        .unwrap_or_default();

        let mut decks_map: HashMap<String, (i64, i64, i64)> = HashMap::new();
        let mut arch_map: HashMap<String, (i64, i64, i64)> = HashMap::new();
        let mut won_decks: HashSet<String> = HashSet::new();
        let mut defeated_archs: HashSet<String> = HashSet::new();
        let mut lost_archs: HashSet<String> = HashSet::new();
        let mut avenged_rival = false;
        let mut bo3_comeback = false;
        let mut best_streak = 0i64;
        let mut cur_streak = 0i64;
        for gr in season_games.iter().rev() {
            let bot_id: String = gr.try_get(0).unwrap_or_default();
            let deck_label: String = gr
                .try_get::<Option<String>, _>(1)
                .ok()
                .flatten()
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "Deck".into());
            let met = self.roster.bot(&bot_id);
            let arch = gr
                .try_get::<Option<String>, _>(2)
                .ok()
                .flatten()
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| met.map(LadderBot::effective_archetype).unwrap_or_else(|| "midrange".into()));
            let st: String = gr.try_get(3).unwrap_or_default();
            let gscore: Option<String> = gr.try_get(4).ok().flatten();
            let ds = decks_map.entry(deck_label.clone()).or_insert((0, 0, 0));
            let as_ = arch_map.entry(arch.clone()).or_insert((0, 0, 0));
            match st.as_str() {
                "won" => {
                    ds.0 += 1;
                    as_.0 += 1;
                    won_decks.insert(deck_label);
                    defeated_archs.insert(arch.clone());
                    if lost_archs.contains(&arch) {
                        avenged_rival = true;
                    }
                    if gscore.as_deref() == Some("2-1") {
                        bo3_comeback = true;
                    }
                    cur_streak += 1;
                    best_streak = best_streak.max(cur_streak);
                }
                "lost" => {
                    ds.1 += 1;
                    as_.1 += 1;
                    lost_archs.insert(arch);
                    cur_streak = 0;
                }
                _ => {
                    ds.2 += 1;
                    as_.2 += 1;
                    cur_streak = 0;
                }
            }
        }
        let mut deck_stats: Vec<(String, i64, i64, i64)> =
            decks_map.into_iter().map(|(d, (w, l, dr))| (d, w, l, dr)).collect();
        deck_stats.sort_by(|a, b| (b.1 + b.2 + b.3).cmp(&(a.1 + a.2 + a.3)).then_with(|| a.0.cmp(&b.0)));
        let deck_stats_json: Vec<Value> = deck_stats
            .into_iter()
            .map(|(deck, w, l, dr)| json!({"deck": deck, "won": w, "lost": l, "drew": dr}))
            .collect();

        let mut arch_stats: Vec<(String, i64, i64, i64)> =
            arch_map.iter().map(|(a, (w, l, dr))| (a.clone(), *w, *l, *dr)).collect();
        arch_stats.sort_by(|a, b| (b.1 + b.2 + b.3).cmp(&(a.1 + a.2 + a.3)).then_with(|| a.0.cmp(&b.0)));
        let arch_stats_json: Vec<Value> = arch_stats
            .into_iter()
            .map(|(archetype, w, l, dr)| json!({"archetype": archetype, "won": w, "lost": l, "drew": dr}))
            .collect();

        let mut contracts = vec![
            contract_json("versatile", won_decks.len() as i64, 3),
            contract_json("field-tested", defeated_archs.len() as i64, 5),
            contract_json("streak-master", best_streak, 5),
            contract_json("rival-avenged", i64::from(avenged_rival), 1),
        ];
        if queue == "bo3" {
            contracts.push(contract_json("bo3-comeback", i64::from(bo3_comeback), 1));
        }

        let field_meta = if format != "limited" && self.roster.is_loaded() {
            let bots = self.roster.bots_for(&format, &queue);
            let bot_ratings = self.bot_ratings_map(&format, &queue).await;
            let near = ladder_roster::candidates_by_deck(&bots, &bot_ratings, player_rating.rating, 0.0, 14);
            let mut field_map: HashMap<String, (i64, Vec<String>)> = HashMap::new();
            for c in near {
                let arch = c.bot.effective_archetype();
                let entry = field_map.entry(arch).or_insert_with(|| (0, Vec::new()));
                entry.0 += 1;
                if entry.1.len() < 3 {
                    if let Some(dname) = c.bot.deck_name.as_deref().filter(|s| !s.is_empty()) {
                        if !entry.1.iter().any(|x| x == dname) {
                            entry.1.push(dname.to_string());
                        }
                    }
                }
            }
            let mut list: Vec<(String, i64, Vec<String>)> =
                field_map.into_iter().map(|(a, (d, s))| (a, d, s)).collect();
            list.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
            list.truncate(6);
            list.into_iter()
                .map(|(arch, decks, samples)| {
                    let (aw, al, _) = arch_map.get(&arch).copied().unwrap_or((0, 0, 0));
                    json!({
                        "archetype": arch,
                        "decks": decks,
                        "won": aw,
                        "lost": al,
                        "sampleDecks": samples,
                    })
                })
                .collect()
        } else {
            Vec::new()
        };

        // Recent games
        let recent_rows = sqlx::query(
            "SELECT `id`, `status`, `bot`, `deck`, `bot_archetype`, `step_before`, `step_after`, \
             `turns`, `game_score`, `started`, `ended`, `bot_deck` \
             FROM `ladder_games` WHERE `user` = ? AND `format` = ? AND `queue` = ? AND `status` != 'void' \
             ORDER BY `started` DESC LIMIT 10",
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
                let met = self.roster.bot(&bot_id);
                let opp_json = match met {
                    Some(b) => b.to_opponent_json(),
                    None => json!({
                        "botId": bot_id,
                        "name": display_bot_name(&bot_id),
                        "archetype": arch.clone().unwrap_or_else(|| "midrange".into()),
                    }),
                };
                let inspectable = st != "playing" && (met.is_some() || bot_deck.is_some());
                json!({
                    "id": id,
                    "status": st,
                    "opponent": opp_json,
                    "deck": deck,
                    "botArchetype": arch.or_else(|| met.map(LadderBot::effective_archetype)),
                    "stepBefore": sb,
                    "stepAfter": sa,
                    "delta": delta,
                    "turns": turns,
                    "gameScore": game_score,
                    "inspectable": inspectable,
                    "started": started,
                    "ended": ended,
                })
            })
            .collect();

        let (playing_table_id, playing_game_id) = self.active_ranked_game(&key, now).await;
        let is_playing = playing_table_id.is_some() || playing_game_id.is_some();
        let rank_idx = (step / RANK_STEPS).clamp(0, 5) as usize;
        let floor_step = if step >= MYTHIC_STEP {
            MYTHIC_STEP
        } else if rank_idx == 0 {
            step
        } else if rank_idx == 1 {
            step - pips
        } else {
            rank_idx as i64 * RANK_STEPS
        };
        let floor_label = rank_info(floor_step).3;
        let next_reward_rank = if step < MYTHIC_STEP { Some(RANKS[(rank_idx + 1).min(5)]) } else { None };
        let next_reward_token = next_reward_rank.is_some_and(|r| TOKEN_RANKS.contains(&r));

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
            "mythicRating": if step >= MYTHIC_STEP && format != "limited" { json!(player_rating.rating.round() as i64) } else { Value::Null },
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
            "nextRewardRank": next_reward_rank,
            "nextRewardToken": next_reward_token,
            "fieldMeta": field_meta,
            "deckStats": deck_stats_json,
            "archetypeStats": arch_stats_json,
            "contracts": contracts,
        }))
    }

    async fn rpc_ladder_opponent(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let key = user.to_lowercase();
        let format = params.first().and_then(Value::as_str).unwrap_or("standard").trim().to_lowercase();
        let queue = params.get(1).and_then(Value::as_str).unwrap_or("open").trim().to_lowercase();
        let now = self.now();
        if let Some(bot) = self.pick_bot(&key, &format, &queue, now).await {
            let history = self.recent_finished_games(&key, &format, &queue, 100).await;
            let mut vs_won = 0i64;
            let mut vs_lost = 0i64;
            for g in history {
                let same = g.bot == bot.id || (bot.deck.is_some() && g.bot_deck.as_deref() == bot.deck.as_deref());
                if same {
                    if g.status == "won" {
                        vs_won += 1;
                    } else if g.status == "lost" {
                        vs_lost += 1;
                    }
                }
            }
            return Outcome::Result(bot.to_blind_opponent_json(vs_won, vs_lost));
        }
        Outcome::Result(fallback_opponent_json(&format, 0))
    }

    async fn rpc_ladder_play(
        &self,
        caller: &Caller,
        params: &[Value],
        default_queue: &str,
        catalog: Option<&Catalog>,
    ) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let key = user.to_lowercase();
        let format = params.first().and_then(Value::as_str).unwrap_or("standard").trim().to_lowercase();
        let now = self.now();
        let (active_tid, active_gid) = self.active_ranked_game(&key, now).await;
        if active_tid.is_some() || active_gid.is_some() {
            return Outcome::error(INVALID_PARAMS, "Finish your ranked game first: one at a time.");
        }

        let (queue, pod, player_deck) = if default_queue == "league" {
            let lpool = self.league_pool();
            self.ensure_league_tables(&lpool).await;
            let pod = params.get(2).and_then(Value::as_bool).unwrap_or(false) && format == "commander";
            let deck = match params.get(1) {
                Some(Value::String(deck_id)) if !deck_id.trim().is_empty() => {
                    let deck_id = deck_id.trim();
                    let row = sqlx::query(
                        "SELECT `name`, `format`, `deck`, `updated` FROM `league_decks` WHERE `id` = ? AND `user` = ?",
                    )
                    .bind(deck_id)
                    .bind(&key)
                    .fetch_optional(&lpool)
                    .await
                    .ok()
                    .flatten();
                    match row {
                        Some(r) => {
                            let dname: String = r.try_get(0).unwrap_or_default();
                            let dfmt: String = r.try_get(1).unwrap_or_default();
                            let raw: String = r.try_get(2).unwrap_or_else(|_| "{}".into());
                            let upd: i64 = r.try_get(3).unwrap_or(0);
                            if !dfmt.is_empty() && dfmt != format {
                                return Outcome::error(
                                    INVALID_PARAMS,
                                    format!("That deck is a {} deck.", cap_format(&dfmt)),
                                );
                            }
                            let parsed = serde_json::from_str::<Value>(&raw).unwrap_or_else(|_| json!({}));
                            let view =
                                self.league_deck_view(user, deck_id, &dname, &format, &parsed, upd, catalog).await;
                            if let Some(missing) = view["missing"].as_array().filter(|a| !a.is_empty()) {
                                let preview: Vec<&str> = missing.iter().take(3).filter_map(Value::as_str).collect();
                                return Outcome::error(
                                    INVALID_PARAMS,
                                    format!("You don't own every card in {dname}: {}.", preview.join("; ")),
                                );
                            }
                            if let Some(illegal) = view["illegal"].as_array().filter(|a| !a.is_empty()) {
                                let preview: Vec<&str> = illegal.iter().take(3).filter_map(Value::as_str).collect();
                                return Outcome::error(
                                    INVALID_PARAMS,
                                    format!("{dname} isn't legal in {}: {}.", cap_format(&format), preview.join("; ")),
                                );
                            }
                            if !deck_has_cards(&parsed) {
                                return Outcome::error(INVALID_PARAMS, "League deck has no cards.");
                            }
                            parsed
                        }
                        None => return Outcome::error(INVALID_PARAMS, "League deck not found"),
                    }
                }
                _ => return Outcome::error(INVALID_PARAMS, "Select a saved League deck to play."),
            };
            ("league".to_string(), pod, deck)
        } else {
            let q = match params.get(2) {
                None | Some(Value::Null) => default_queue.to_string(),
                Some(Value::String(s)) => {
                    let trimmed = s.trim().to_lowercase();
                    if trimmed.is_empty() {
                        default_queue.to_string()
                    } else {
                        trimmed
                    }
                }
                Some(_) => return Outcome::error(INVALID_PARAMS, "Invalid ladder queue."),
            };
            if !matches!(q.as_str(), "open" | "bo3" | "pod") {
                return Outcome::error(INVALID_PARAMS, format!("Invalid ladder queue: {q}."));
            }
            let pod = (q == "pod") && format == "commander";
            let deck = match params.get(1) {
                Some(v) if deck_has_cards(v) => v.clone(),
                _ => fallback_bot_deck(&format, 0),
            };
            (q, pod, deck)
        };

        let deck_type = format_to_deck_type(&format);
        if default_queue != "league" {
            if let Some(cat) = catalog {
                let problems = deck_legality_problems(cat, deck_type, &player_deck).await;
                if !problems.is_empty() {
                    return Outcome::error(
                        INVALID_PARAMS,
                        format!("This deck isn't legal in {}: {}.", cap_format(&format), problems.join("; ")),
                    );
                }
            }
        }

        let player_deck_name = player_deck.get("name").and_then(Value::as_str).unwrap_or("").to_string();
        let is_commander = format == "commander";
        let is_brawl = format == "brawl";
        let wins_needed = if queue == "bo3" { 2u64 } else { 1u64 };

        let mut seats =
            vec![SeatLaunch { name: user.to_string(), player_type: "HUMAN".into(), skill: 6, deck: player_deck }];

        let (
            primary_id,
            primary_name,
            primary_skill,
            primary_ai,
            primary_pb,
            primary_deck_path,
            primary_arch,
            primary_opp_json,
            pod_opponents_val,
            pod_bot_ids,
        ) = if self.roster.is_loaded() {
            let bots = if pod {
                self.pick_pod_bots(&key, &format, &queue, now).await
            } else {
                self.pick_bot(&key, &format, &queue, now).await.into_iter().collect()
            };
            if bots.is_empty() {
                return Outcome::error(INTERNAL_ERROR, format!("No ladder bots available for {format}."));
            }
            let primary = bots[0].clone();
            let mut opp_jsons = Vec::with_capacity(bots.len());
            let mut ids = Vec::with_capacity(bots.len());
            for bot in &bots {
                let bdeck = match self.roster.load_bot_deck(bot) {
                    Ok(d) => d,
                    Err(e) => {
                        return Outcome::error(INTERNAL_ERROR, format!("The opponent's deck can't be read: {e}"));
                    }
                };
                seats.push(SeatLaunch {
                    name: bot.display_name().to_string(),
                    player_type: "COMPUTER_MAD".into(),
                    skill: bot.skill.clamp(1, 7),
                    deck: bdeck,
                });
                opp_jsons.push(bot.to_opponent_json());
                ids.push(bot.id.clone());
            }
            let pod_opps = if pod { Some(Value::Array(opp_jsons)) } else { None };
            (
                primary.id.clone(),
                primary.display_name().to_string(),
                primary.skill.clamp(1, 7),
                primary.ai.clone(),
                primary.playbook.clone(),
                primary.deck.clone().unwrap_or_else(|| primary.id.clone()),
                primary.effective_archetype(),
                primary.to_opponent_json(),
                pod_opps,
                ids,
            )
        } else {
            let opp = fallback_opponent_json(&format, 0);
            let bdeck = fallback_bot_deck(&format, 0);
            let pod_opps = if pod {
                let mut list = Vec::new();
                for idx in 0..3 {
                    let b = fallback_opponent_json(&format, idx);
                    seats.push(SeatLaunch {
                        name: b["name"].as_str().unwrap_or("Arena Bot").to_string(),
                        player_type: "COMPUTER_MAD".into(),
                        skill: 6,
                        deck: fallback_bot_deck(&format, idx),
                    });
                    list.push(b);
                }
                Some(Value::Array(list))
            } else {
                seats.push(SeatLaunch {
                    name: opp["name"].as_str().unwrap_or("Arena Bot").to_string(),
                    player_type: "COMPUTER_MAD".into(),
                    skill: 6,
                    deck: bdeck.clone(),
                });
                None
            };
            (
                opp["botId"].as_str().unwrap_or("bot-1").to_string(),
                opp["name"].as_str().unwrap_or("Arena Bot").to_string(),
                6,
                None,
                None,
                bdeck.to_string(),
                opp["archetype"].as_str().unwrap_or("midrange").to_string(),
                opp,
                pod_opps,
                Vec::new(),
            )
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
        let starting_life = if is_commander {
            40
        } else if is_brawl {
            25
        } else {
            20
        };
        let table_name = format!("Ranked {} ({}): {} vs {}", format, queue, user, primary_name);
        let pod_names: Vec<String> = pod_opponents_val
            .as_ref()
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| item.get("name").and_then(Value::as_str))
                    .map(str::trim)
                    .filter(|name| !name.is_empty())
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        let career_opponent = ladder_career_opponent_label(
            &primary_name,
            primary_opp_json.get("deckName").and_then(Value::as_str),
            &pod_names,
        );
        let mut options = json!({
            "rated": true,
            "ladder": true,
            "queue": queue,
            "format": format,
            "winsNeeded": wins_needed,
            "startingLife": starting_life,
            "rollbackTurnsAllowed": false,
            "aiSkill": primary_skill,
            "noAdvice": "Ranked games do not allow hints.",
            "noPractice": "Ranked games do not allow practice tools.",
            "career": {
                "user": user,
                "kind": if queue == "league" { "league" } else { "ladder" },
                "opponent": career_opponent,
                "tier": 2,
            },
        });
        if let Some(pin) = primary_ai.as_deref().filter(|s| !s.is_empty()) {
            options["aiPin"] = json!(pin);
        }
        if let Some(pb) = primary_pb.as_deref().filter(|s| !s.is_empty()) {
            options["aiPlaybook"] = json!(pb);
        }
        if pod && !pod_bot_ids.is_empty() {
            options["podBotIds"] = json!(pod_bot_ids);
        }

        // Build warm list from AI/bot decks only (seats[0] is the caller's deck, already warmed on client).
        let warm = crate::lobby::warm_from_decks(seats.iter().skip(1).map(|s| &s.deck));

        // Clear sticky pick before launching; restore if launch fails.
        self.clear_pick(&key, &format, &queue).await;
        let (table_id, game_id) =
            match self.lobby.create_and_start_match(user, &table_name, game_type, deck_type, options, seats) {
                Ok(ids) => ids,
                Err(e) => {
                    if self.roster.is_loaded() {
                        self.restore_pick(&key, &format, &queue, &primary_id, now).await;
                    }
                    return Outcome::error(INVALID_PARAMS, e);
                }
            };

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
        .bind(&primary_id)
        .bind(&player_deck_name)
        .bind(now)
        .bind(&primary_deck_path)
        .bind(&primary_arch)
        .execute(&self.pool)
        .await;
        Outcome::Result(json!({
            "tableId": table_id,
            "gameId": game_id,
            "opponent": primary_opp_json,
            "podOpponents": pod_opponents_val.unwrap_or(Value::Null),
            "warm": warm,
        }))
    }

    async fn rpc_ladder_result(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let key = user.to_lowercase();
        let table_id = params.first().and_then(Value::as_str).unwrap_or("");
        if let Some(cached) = self.results_cache.lock().unwrap().get(table_id).cloned() {
            if cached.get("_user").and_then(Value::as_str).is_some_and(|u| u.eq_ignore_ascii_case(&key)) {
                let mut clean = cached;
                if let Some(obj) = clean.as_object_mut() {
                    obj.remove("_user");
                }
                return Outcome::Result(clean);
            }
        }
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
        let bot_id: String = r.try_get(3).unwrap_or_default();
        let step_before: i64 = r.try_get::<Option<i64>, _>(4).ok().flatten().unwrap_or(0);
        let step_after: i64 = r.try_get::<Option<i64>, _>(5).ok().flatten().unwrap_or(0);
        let rating_after: f64 = r.try_get::<Option<f64>, _>(7).ok().flatten().unwrap_or(start_rating_for(&queue));
        let opp_json = self
            .roster
            .bot(&bot_id)
            .map(LadderBot::to_opponent_json)
            .unwrap_or_else(|| fallback_opponent_json(&fmt, 0));
        Outcome::Result(json!({
            "tableId": table_id,
            "format": fmt,
            "queue": queue,
            "status": status,
            "opponent": opp_json,
            "stepBefore": step_before,
            "stepAfter": step_after,
            "labelBefore": rank_info(step_before).3,
            "labelAfter": rank_info(step_after).3,
            "delta": step_after - step_before,
            "bonus": false,
            "streakBonus": false,
            "reached": [],
            "cosmetics": [],
            "tokens": 0,
            "packs": 0,
            "wildcards": {},
            "mythicRating": if step_after >= MYTHIC_STEP { json!(rating_after.round() as i64) } else { Value::Null },
        }))
    }

    async fn rpc_ladder_game_deck(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let key = user.to_lowercase();
        let game_id = params.first().and_then(Value::as_str).unwrap_or("");
        let row = sqlx::query(
            "SELECT `id`, `bot`, `bot_archetype`, `bot_deck`, `status` FROM `ladder_games` WHERE `id` = ? AND `user` = ?",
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
        let status: String = r.try_get(4).unwrap_or_default();
        if status == "playing" || status == "void" {
            return Outcome::Result(Value::Null);
        }
        let bot_id: String = r.try_get(1).unwrap_or_default();
        let arch: String = r.try_get::<Option<String>, _>(2).ok().flatten().unwrap_or_else(|| "midrange".into());
        let bot_deck_raw: String = r.try_get::<Option<String>, _>(3).ok().flatten().unwrap_or_default();

        if let Some(bot) = self.roster.bot(&bot_id) {
            if let Ok(deck) = self.roster.load_bot_deck(bot) {
                return Outcome::Result(json!({
                    "gameId": r.try_get::<String, _>(0).unwrap_or_default(),
                    "botId": bot.id,
                    "opponentName": bot.display_name(),
                    "deckName": bot.deck_name.as_deref().unwrap_or_else(|| deck.get("name").and_then(Value::as_str).unwrap_or("")),
                    "archetype": bot.effective_archetype(),
                    "colors": bot.colors.as_deref().unwrap_or(""),
                    "tagline": bot.tagline.as_deref().unwrap_or(""),
                    "main": summarize_deck_field(&deck, "cards"),
                    "sideboard": summarize_deck_field(&deck, "sideboard"),
                }));
            }
        }

        // Legacy fallback for historical games played before BotRoster was wired.
        if bot_deck_raw.trim_start().starts_with('{') {
            let bot_deck: Value = serde_json::from_str(&bot_deck_raw).unwrap_or_else(|_| json!({}));
            let deck_name = bot_deck.get("name").and_then(Value::as_str).unwrap_or("").to_string();
            return Outcome::Result(json!({
                "gameId": r.try_get::<String, _>(0).unwrap_or_default(),
                "botId": bot_id,
                "opponentName": display_bot_name(&bot_id),
                "deckName": deck_name,
                "archetype": arch,
                "colors": "",
                "tagline": "",
                "main": summarize_deck_field(&bot_deck, "cards"),
                "sideboard": summarize_deck_field(&bot_deck, "sideboard"),
            }));
        }
        Outcome::Result(Value::Null)
    }

    async fn rpc_ladder_mythic_standings(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let key = user.to_lowercase();
        let format = params.first().and_then(Value::as_str).unwrap_or("standard").trim().to_lowercase();
        let queue = params.get(1).and_then(Value::as_str).unwrap_or("open").trim().to_lowercase();
        let include_bots = params.get(2).and_then(Value::as_bool).unwrap_or(true);
        let season = self.active_season(self.now()).await;

        let rows = sqlx::query(
            "SELECT s.`user`, COALESCE(r.`rating`, ?), s.`won` + s.`lost` + s.`drew` \
             FROM `ladder_standing` s \
             LEFT JOIN `ladder_rating` r ON r.`subject` = ('user:' || s.`user`) \
             AND r.`format` = s.`format` AND r.`queue` = s.`queue` \
             WHERE s.`format` = ? AND s.`queue` = ? AND s.`season` = ? \
             ORDER BY COALESCE(r.`rating`, ?) DESC LIMIT 50",
        )
        .bind(start_rating_for(&queue))
        .bind(&format)
        .bind(&queue)
        .bind(season)
        .bind(start_rating_for(&queue))
        .fetch_all(&self.pool)
        .await
        .unwrap_or_default();

        let mut combined: Vec<(i64, bool, Value)> = Vec::new();
        for r in rows {
            let name: String = r.try_get(0).unwrap_or_default();
            let rating = r.try_get::<f64, _>(1).unwrap_or_else(|_| start_rating_for(&queue)).round() as i64;
            let games: i64 = r.try_get(2).unwrap_or(0);
            combined.push((
                rating,
                false,
                json!({
                    "name": name,
                    "rating": rating,
                    "bot": false,
                    "games": games,
                    "you": name.eq_ignore_ascii_case(&key),
                }),
            ));
        }

        if include_bots && self.roster.is_loaded() {
            let bot_ratings = self.bot_ratings_map(&format, &queue).await;
            let mut best_by_deck: HashMap<&str, (i64, Value)> = HashMap::new();
            for bot in self.roster.bots_for(&format, &queue) {
                let rating =
                    bot_ratings.get(&bot.id).copied().unwrap_or_else(|| bot.start_rating()).rating.round() as i64;
                let deck_key = bot.deck_key();
                let replace = best_by_deck.get(deck_key).is_none_or(|(prev, _)| rating > *prev);
                if replace {
                    best_by_deck.insert(
                        deck_key,
                        (
                            rating,
                            json!({
                                "name": bot.display_name(),
                                "rating": rating,
                                "bot": true,
                                "deckName": bot.deck_name,
                                "archetype": bot.effective_archetype(),
                                "colors": bot.colors,
                                "games": bot.games.unwrap_or(0),
                            }),
                        ),
                    );
                }
            }
            let mut bots: Vec<(i64, Value)> = best_by_deck.into_values().collect();
            bots.sort_by_key(|a| std::cmp::Reverse(a.0));
            bots.truncate(25);
            for (rating, val) in bots {
                combined.push((rating, true, val));
            }
        }

        combined.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
        let out: Vec<Value> = combined
            .into_iter()
            .enumerate()
            .map(|(idx, (_, _, mut val))| {
                if let Some(obj) = val.as_object_mut() {
                    obj.insert("rank".into(), json!(idx + 1));
                }
                val
            })
            .collect();
        Outcome::Result(Value::Array(out))
    }

    /// Updates a player's Glicko-2 rating and ladder pips after a ranked game finishes.
    pub async fn record_ranked_outcome(&self, user: &str, queue: &str, format: &str, won: bool, opp_rating: f64) {
        let key = user.to_lowercase();
        let now = self.now();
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
        let p_before = self.player_rating(&key, format, queue, now).await;
        let games: i64 = sqlx::query_scalar(
            "SELECT `games` FROM `ladder_rating` WHERE `subject` = ? AND `format` = ? AND `queue` = ?",
        )
        .bind(&subj)
        .bind(format)
        .bind(queue)
        .fetch_optional(&self.pool)
        .await
        .ok()
        .flatten()
        .unwrap_or(0);
        let opp = GlickoRating { rating: opp_rating, rd: 150.0, volatility: START_VOLATILITY };
        let p_after = glicko2_update(p_before, opp, if won { 1.0 } else { 0.0 }, PLAYER_MIN_RD);
        let (new_step, new_streak, _bonus) = ladder_step_after(step, streak, if won { 1.0 } else { 0.0 });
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
             VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&subj)
        .bind(format)
        .bind(queue)
        .bind(p_after.rating)
        .bind(p_after.rd)
        .bind(p_after.volatility)
        .bind(games + 1)
        .bind(now)
        .execute(&self.pool)
        .await;
    }

    #[allow(clippy::too_many_arguments)]
    async fn pay_rank_rewards(
        &self,
        user_key: &str,
        format: &str,
        queue: &str,
        season: i64,
        first: bool,
        peak_before: i64,
        peak_after: i64,
        reached: &[String],
        league_wins: i64,
        won: bool,
        now: i64,
    ) -> (Vec<Value>, i64, i64, serde_json::Map<String, Value>) {
        let mut cosmetics = Vec::new();
        let mut tokens = 0i64;
        let mut packs = 0i64;
        let mut wildcards = serde_json::Map::new();
        let career_pool = self.career_pool.read().unwrap().clone();
        if let Some(pool) = &career_pool {
            self.ensure_career_aux_tables(pool).await;
            let _ = sqlx::query(
                "INSERT OR IGNORE INTO `profile` (`user`, `created`, `starter`, `coins`) VALUES (?, ?, '', 0)",
            )
            .bind(user_key)
            .bind(now)
            .execute(pool)
            .await;
        }

        if queue == "league" {
            let from_tier = if first { 0 } else { tier_index(peak_before) + 1 };
            let to_tier = tier_index(peak_after);
            let mut new_tiers = 0i64;
            for t in from_tier.max(1)..=to_tier {
                let key_rank = format!("tier-{t}");
                let paid = sqlx::query(
                    "INSERT OR IGNORE INTO `ladder_rewards` (`user`, `format`, `queue`, `season`, `rank`, `paid`) \
                     VALUES (?, ?, 'league', ?, ?, ?)",
                )
                .bind(user_key)
                .bind(format)
                .bind(season)
                .bind(&key_rank)
                .bind(now)
                .execute(&self.pool)
                .await
                .map(|r| r.rows_affected() == 1)
                .unwrap_or(false);
                if paid {
                    new_tiers += 1;
                }
            }
            if new_tiers > 0 {
                let lpool = self.league_pool();
                self.ensure_league_tables(&lpool).await;
                let _ = sqlx::query(
                    "INSERT INTO `league_tokens` (`user`, `format`, `tokens`) VALUES (?, ?, ?) \
                     ON CONFLICT(`user`, `format`) DO UPDATE SET `tokens` = `tokens` + excluded.`tokens`",
                )
                .bind(user_key)
                .bind(format)
                .bind(new_tiers)
                .execute(&lpool)
                .await;
                packs += new_tiers;
            }
            if let Some(pool) = &career_pool {
                for rank in reached {
                    let paid = sqlx::query(
                        "INSERT OR IGNORE INTO `ladder_rewards` (`user`, `format`, `queue`, `season`, `rank`, `paid`) \
                         VALUES (?, ?, 'league', ?, ?, ?)",
                    )
                    .bind(user_key)
                    .bind(format)
                    .bind(season)
                    .bind(rank)
                    .bind(now)
                    .execute(&self.pool)
                    .await
                    .map(|r| r.rows_affected() == 1)
                    .unwrap_or(false);
                    if !paid {
                        continue;
                    }
                    self.unlock_rank_cosmetics(pool, user_key, rank, now, &mut cosmetics).await;
                    if rank != "bronze" {
                        let rarity = if rank == "gold" { "mythic" } else { "rare" };
                        let col = if rarity == "mythic" { "wc_mythic" } else { "wc_rare" };
                        let q = format!("UPDATE `profile` SET `{col}` = `{col}` + 1 WHERE `user` = ?");
                        let _ = sqlx::query(&q).bind(user_key).execute(pool).await;
                        let prev = wildcards.get(rarity).and_then(Value::as_i64).unwrap_or(0);
                        wildcards.insert(rarity.into(), json!(prev + 1));
                    }
                }
                if won && league_wins > 0 && league_wins % LEAGUE_WINS_PER_WILDCARD == 0 {
                    let _ = sqlx::query("UPDATE `profile` SET `wc_uncommon` = `wc_uncommon` + 1 WHERE `user` = ?")
                        .bind(user_key)
                        .execute(pool)
                        .await;
                    let prev = wildcards.get("uncommon").and_then(Value::as_i64).unwrap_or(0);
                    wildcards.insert("uncommon".into(), json!(prev + 1));
                }
            }
        } else {
            // Open / Bo3 / Pod: lifetime rank reward per format
            for rank in reached {
                let paid = sqlx::query(
                    "INSERT OR IGNORE INTO `ladder_rewards` (`user`, `format`, `queue`, `season`, `rank`, `paid`) \
                     VALUES (?, ?, 'open', ?, ?, ?)",
                )
                .bind(user_key)
                .bind(format)
                .bind(LEAGUE_LIFETIME_SEASON)
                .bind(rank)
                .bind(now)
                .execute(&self.pool)
                .await
                .map(|r| r.rows_affected() == 1)
                .unwrap_or(false);
                if !paid {
                    continue;
                }
                if let Some(pool) = &career_pool {
                    self.unlock_rank_cosmetics(pool, user_key, rank, now, &mut cosmetics).await;
                    if TOKEN_RANKS.contains(&rank.as_str()) {
                        let _ = sqlx::query(
                            "UPDATE `profile` SET `capsule_tokens` = `capsule_tokens` + 1 WHERE `user` = ?",
                        )
                        .bind(user_key)
                        .execute(pool)
                        .await;
                        tokens += 1;
                    }
                }
            }
        }
        (cosmetics, tokens, packs, wildcards)
    }

    async fn unlock_rank_cosmetics(
        &self,
        pool: &SqlitePool,
        user_key: &str,
        rank: &str,
        now: i64,
        out: &mut Vec<Value>,
    ) {
        for item in &self.ladder_cosmetics {
            if item.rank != rank {
                continue;
            }
            let added =
                sqlx::query("INSERT OR IGNORE INTO `unlocks` (`user`, `kind`, `item`, `at`) VALUES (?, ?, ?, ?)")
                    .bind(user_key)
                    .bind(&item.kind)
                    .bind(&item.id)
                    .bind(now)
                    .execute(pool)
                    .await
                    .map(|r| r.rows_affected() == 1)
                    .unwrap_or(false);
            if added {
                out.push(json!({"kind": item.kind, "id": item.id}));
            }
        }
    }

    /// Completes a ladder or league match if `table_id` / `game_id` matches a `ladder_games` entry or
    /// if `options` marks the table as ranked/ladder. Updates both player and bot Glicko-2 ratings.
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
            "SELECT `id`, `user`, `format`, `queue`, `season`, `bot` \
             FROM `ladder_games` WHERE (`id` = ? OR `id` = ?) AND `status` = 'playing' LIMIT 1",
        )
        .bind(table_id)
        .bind(game_id)
        .fetch_optional(&self.pool)
        .await
        .ok()
        .flatten();
        if let Some(r) = row {
            let now = self.now();
            let lg_id: String = r.try_get(0).unwrap_or_default();
            let user_key: String = r.try_get::<String, _>(1).unwrap_or_default().to_lowercase();
            let format: String = r.try_get(2).unwrap_or_else(|_| "standard".into());
            let queue: String = r.try_get(3).unwrap_or_else(|_| "open".into());
            let season: i64 = r.try_get(4).unwrap_or(0);
            let bot_id: String = r.try_get(5).unwrap_or_default();

            let standing_row = sqlx::query(
                "SELECT `step`, `peak`, `streak`, `won`, `lost`, `drew` \
                 FROM `ladder_standing` WHERE `user` = ? AND `format` = ? AND `queue` = ? AND `season` = ?",
            )
            .bind(&user_key)
            .bind(&format)
            .bind(&queue)
            .bind(season)
            .fetch_optional(&self.pool)
            .await
            .ok()
            .flatten();
            let first = standing_row.is_none();
            let (step_before, peak_before, streak_before, won_before, lost_before, drew_before) = match standing_row {
                Some(sr) => (
                    sr.try_get::<i64, _>(0).unwrap_or(0),
                    sr.try_get::<i64, _>(1).unwrap_or(0),
                    sr.try_get::<i64, _>(2).unwrap_or(0),
                    sr.try_get::<i64, _>(3).unwrap_or(0),
                    sr.try_get::<i64, _>(4).unwrap_or(0),
                    sr.try_get::<i64, _>(5).unwrap_or(0),
                ),
                None => (0, 0, 0, 0, 0, 0),
            };

            let score = match match_winner.filter(|w| !w.is_empty()) {
                Some(winner) => {
                    if winner.eq_ignore_ascii_case(&user_key) {
                        1.0
                    } else {
                        0.0
                    }
                }
                None => 0.5,
            };
            let status = if score >= 1.0 {
                "won"
            } else if score <= 0.0 {
                "lost"
            } else {
                "drew"
            };

            let p_before = self.player_rating(&user_key, &format, &queue, now).await;
            let bot_opt = self.roster.bot(&bot_id);
            let b_before = match bot_opt {
                Some(b) => self.bot_rating(b, &queue).await,
                None => GlickoRating { rating: start_rating_for(&queue), rd: 150.0, volatility: START_VOLATILITY },
            };
            let p_after = glicko2_update(p_before, b_before, score, PLAYER_MIN_RD);
            let b_after = glicko2_update(b_before, p_before, 1.0 - score, BOT_MIN_RD);

            let p_subj = format!("user:{user_key}");
            let p_games: i64 = sqlx::query_scalar(
                "SELECT `games` FROM `ladder_rating` WHERE `subject` = ? AND `format` = ? AND `queue` = ?",
            )
            .bind(&p_subj)
            .bind(&format)
            .bind(&queue)
            .fetch_optional(&self.pool)
            .await
            .ok()
            .flatten()
            .unwrap_or(0);
            let _ = sqlx::query(
                "INSERT OR REPLACE INTO `ladder_rating` \
                 (`subject`, `format`, `queue`, `rating`, `rd`, `volatility`, `games`, `updated`) \
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(&p_subj)
            .bind(&format)
            .bind(&queue)
            .bind(p_after.rating)
            .bind(p_after.rd)
            .bind(p_after.volatility)
            .bind(p_games + 1)
            .bind(now)
            .execute(&self.pool)
            .await;

            if let Some(bot) = bot_opt {
                let b_subj = format!("bot:{}", bot.id);
                let b_games_prev: Option<i64> = sqlx::query_scalar(
                    "SELECT `games` FROM `ladder_rating` WHERE `subject` = ? AND `format` = ? AND `queue` = ?",
                )
                .bind(&b_subj)
                .bind(&format)
                .bind(&queue)
                .fetch_optional(&self.pool)
                .await
                .ok()
                .flatten();
                let b_games = b_games_prev.unwrap_or_else(|| bot.games.unwrap_or(0)) + 1;
                let _ = sqlx::query(
                    "INSERT OR REPLACE INTO `ladder_rating` \
                     (`subject`, `format`, `queue`, `rating`, `rd`, `volatility`, `games`, `updated`) \
                     VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
                )
                .bind(&b_subj)
                .bind(&format)
                .bind(&queue)
                .bind(b_after.rating)
                .bind(b_after.rd)
                .bind(b_after.volatility)
                .bind(b_games)
                .bind(now)
                .execute(&self.pool)
                .await;
            }

            let (step_after, streak_after, bonus) = ladder_step_after(step_before, streak_before, score);
            let peak_after = peak_before.max(step_after);
            let won_after = won_before + i64::from(score >= 1.0);
            let lost_after = lost_before + i64::from(score <= 0.0);
            let drew_after = drew_before + i64::from(score > 0.0 && score < 1.0);

            let from_rank = if first { -1 } else { (peak_before / RANK_STEPS).clamp(0, 5) };
            let to_rank = (peak_after / RANK_STEPS).clamp(0, 5);
            let reached: Vec<String> =
                ((from_rank + 1)..=to_rank).map(|r| RANKS[r.clamp(0, 5) as usize].to_string()).collect();

            let _ = sqlx::query(
                "INSERT OR REPLACE INTO `ladder_standing` \
                 (`user`, `format`, `queue`, `season`, `step`, `peak`, `streak`, `won`, `lost`, `drew`, `updated`) \
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(&user_key)
            .bind(&format)
            .bind(&queue)
            .bind(season)
            .bind(step_after)
            .bind(peak_after)
            .bind(streak_after)
            .bind(won_after)
            .bind(lost_after)
            .bind(drew_after)
            .bind(now)
            .execute(&self.pool)
            .await;

            let (cosmetics, tokens, packs, wildcards) = self
                .pay_rank_rewards(
                    &user_key,
                    &format,
                    &queue,
                    season,
                    first,
                    peak_before,
                    peak_after,
                    &reached,
                    won_after,
                    score >= 1.0,
                    now,
                )
                .await;

            let _ = sqlx::query(
                "UPDATE `ladder_games` SET `status` = ?, `ended` = ?, `step_before` = ?, `step_after` = ?, \
                 `rating_before` = ?, `rating_after` = ?, `turns` = ? WHERE `id` = ?",
            )
            .bind(status)
            .bind(now)
            .bind(step_before)
            .bind(step_after)
            .bind(p_before.rating)
            .bind(p_after.rating)
            .bind(i64::from(turns))
            .bind(&lg_id)
            .execute(&self.pool)
            .await;

            let opp_json =
                bot_opt.map(LadderBot::to_opponent_json).unwrap_or_else(|| fallback_opponent_json(&format, 0));
            let pod_opponents: Option<Value> = options.get("podBotIds").and_then(Value::as_array).map(|arr| {
                Value::Array(
                    arr.iter()
                        .filter_map(Value::as_str)
                        .filter_map(|id| self.roster.bot(id).map(LadderBot::to_opponent_json))
                        .collect(),
                )
            });
            let mut cached = json!({
                "_user": user_key,
                "tableId": lg_id,
                "format": format,
                "queue": queue,
                "status": status,
                "opponent": opp_json,
                "stepBefore": step_before,
                "stepAfter": step_after,
                "labelBefore": rank_info(step_before).3,
                "labelAfter": rank_info(step_after).3,
                "delta": step_after - step_before,
                "bonus": bonus,
                "streakBonus": bonus,
                "streak": streak_after,
                "reached": reached,
                "cosmetics": cosmetics,
                "tokens": tokens,
                "packs": packs,
                "wildcards": wildcards,
                "mythicRating": if step_after >= MYTHIC_STEP { json!(p_after.rating.round() as i64) } else { Value::Null },
            });
            if let Some(po) = pod_opponents {
                cached["podOpponents"] = po;
            }
            self.cache_result(&lg_id, cached);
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

/// Standard single-game Glicko-2 update step (retained for callers/tests).
pub fn update_glicko2(rating: f64, rd: f64, opp_rating: f64, opp_rd: f64, score: f64) -> (f64, f64) {
    let p = GlickoRating { rating, rd, volatility: START_VOLATILITY };
    let o = GlickoRating { rating: opp_rating, rd: opp_rd, volatility: START_VOLATILITY };
    let after = glicko2_update(p, o, score, 35.0);
    (after.rating, after.rd)
}

fn start_rating_for(queue: &str) -> f64 {
    if bot_queue(queue) == "league" {
        START_LEAGUE
    } else {
        START_OPEN
    }
}

fn load_ladder_cosmetics(career_dir: Option<&Path>) -> Vec<LadderCosmeticItem> {
    let Some(dir) = career_dir else {
        return Vec::new();
    };
    let path = dir.join("cosmetics.json");
    let Ok(raw) = std::fs::read_to_string(&path) else {
        return Vec::new();
    };
    let Ok(val) = serde_json::from_str::<Value>(&raw) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let collect = |items: &[Value], out: &mut Vec<LadderCosmeticItem>| {
        for item in items {
            let Some(rank) = item.get("ladder").and_then(Value::as_str).filter(|s| !s.is_empty()) else {
                continue;
            };
            let Some(kind) = item.get("kind").and_then(Value::as_str).filter(|s| !s.is_empty()) else {
                continue;
            };
            let Some(id) = item.get("id").and_then(Value::as_str).filter(|s| !s.is_empty()) else {
                continue;
            };
            out.push(LadderCosmeticItem { rank: rank.to_string(), kind: kind.to_string(), id: id.to_string() });
        }
    };
    if let Some(arr) = val.as_array() {
        collect(arr, &mut out);
    } else if let Some(obj) = val.as_object() {
        for v in obj.values() {
            if let Some(arr) = v.as_array() {
                collect(arr, &mut out);
            }
        }
    }
    out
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

/// `LadderRank.after(step, streak, score)` exact rank/tier floor & streak rules.
fn ladder_step_after(step: i64, streak: i64, score: f64) -> (i64, i64, bool) {
    let rank = (step / RANK_STEPS).clamp(0, 5);
    if score >= 1.0 {
        let next_streak = streak + 1;
        let bonus = next_streak >= 3 && rank <= 2;
        let next = (step + if bonus { 2 } else { 1 }).min(MYTHIC_STEP);
        (next, next_streak, bonus)
    } else if score <= 0.0 {
        if rank == 0 || step >= MYTHIC_STEP {
            (step, 0, false)
        } else if rank == 1 {
            let tier_floor = step - (step % PIPS_PER_TIER);
            ((step - 1).max(tier_floor), 0, false)
        } else {
            let rank_floor = rank * RANK_STEPS;
            ((step - 1).max(rank_floor), 0, false)
        }
    } else {
        (step, 0, false)
    }
}

fn tier_index(step: i64) -> i64 {
    step.clamp(0, MYTHIC_STEP) / PIPS_PER_TIER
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

fn contract_json(id: &str, progress: i64, target: i64) -> Value {
    json!({
        "id": id,
        "progress": progress.min(target),
        "target": target,
        "done": progress >= target,
    })
}

fn cap_format(format: &str) -> String {
    let mut chars = format.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + &chars.as_str().to_lowercase(),
        None => String::new(),
    }
}

fn clip_name(name: &str, fallback: &str) -> String {
    let clean = name.trim();
    let chosen = if clean.is_empty() { fallback } else { clean };
    if chosen.len() > LEAGUE_MAX_NAME {
        chosen.chars().take(LEAGUE_MAX_NAME).collect()
    } else {
        chosen.to_string()
    }
}

fn deck_card_count(deck: &Value, include_sideboard: bool) -> i64 {
    let sum_arr = |field: &str| -> i64 {
        deck.get(field)
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .map(|item| {
                        if item.is_string() {
                            1
                        } else {
                            item.get("amount").or_else(|| item.get("quantity")).and_then(Value::as_i64).unwrap_or(1)
                        }
                    })
                    .sum()
            })
            .unwrap_or(0)
    };
    let mut total = sum_arr("cards");
    if include_sideboard {
        total += sum_arr("sideboard") + sum_arr("commanders");
    }
    total
}

async fn deck_legality_problems(cat: &Catalog, deck_type: &str, deck: &Value) -> Vec<String> {
    let Ok(Ok(res)) = cat.validate(deck_type, deck).await else {
        return Vec::new();
    };
    if res.get("valid").and_then(Value::as_bool) == Some(true) {
        return Vec::new();
    }
    let mut problems = Vec::new();
    if let Some(errs) = res.get("errors").and_then(Value::as_array) {
        for e in errs.iter().take(5) {
            let msg = e.get("message").and_then(Value::as_str).or_else(|| e.as_str()).unwrap_or("").trim();
            if !msg.is_empty() {
                problems.push(msg.to_string());
            }
        }
    }
    problems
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

fn ladder_career_opponent_label(primary_name: &str, deck_name: Option<&str>, pod_names: &[String]) -> String {
    if pod_names.len() >= 2 {
        let head = &pod_names[..pod_names.len() - 1];
        let last = &pod_names[pod_names.len() - 1];
        return format!("{} & {last}", head.join(", "));
    }
    let name = primary_name.trim();
    let deck = deck_name.map(str::trim).unwrap_or("");
    if !name.is_empty() && !deck.is_empty() && !name.eq_ignore_ascii_case(deck) {
        return format!("{name} ({deck})");
    }
    if !name.is_empty() {
        name.to_string()
    } else {
        deck.to_string()
    }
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

fn fallback_opponent_json(format: &str, idx: usize) -> Value {
    tracing::warn!(format, idx, "ladder: falling back to synthetic opponent because roster is unavailable");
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
        "commander" => "Variant Magic - Commander",
        "brawl" => "Variant Magic - Brawl",
        _ => "Constructed - Standard",
    }
}

fn fallback_bot_deck(format: &str, idx: usize) -> Value {
    tracing::warn!(format, idx, "ladder: falling back to synthetic bot deck because roster deck is unavailable");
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

fn collect_deck_card_needs(deck: &Value) -> HashMap<String, (i64, String, String)> {
    let mut needs: HashMap<String, (i64, String, String)> = HashMap::new();
    for field in ["cards", "sideboard", "commanders"] {
        let Some(arr) = deck.get(field).and_then(Value::as_array) else { continue };
        for item in arr {
            let (name, qty, set_code, card_number) = if let Some(s) = item.as_str() {
                (s.trim().to_string(), 1i64, String::new(), String::new())
            } else if let Some(n) = item.get("cardName").or_else(|| item.get("name")).and_then(Value::as_str) {
                (
                    n.trim().to_string(),
                    item.get("amount").or_else(|| item.get("quantity")).and_then(Value::as_i64).unwrap_or(1).max(1),
                    item.get("setCode").and_then(Value::as_str).unwrap_or("").trim().to_string(),
                    item.get("cardNumber").and_then(Value::as_str).unwrap_or("").trim().to_string(),
                )
            } else {
                continue;
            };
            if name.is_empty() {
                continue;
            }
            let entry = needs.entry(name).or_insert((0, set_code.clone(), card_number.clone()));
            entry.0 += qty;
            if entry.1.is_empty() && !set_code.is_empty() {
                entry.1 = set_code;
            }
            if entry.2.is_empty() && !card_number.is_empty() {
                entry.2 = card_number;
            }
        }
    }
    needs
}

fn map_catalog_rarity(raw: &str) -> Option<&'static str> {
    match raw.trim().to_ascii_uppercase().as_str() {
        "LAND" => Some("land"),
        "COMMON" => Some("common"),
        "UNCOMMON" => Some("uncommon"),
        "RARE" | "SPECIAL" | "BONUS" => Some("rare"),
        "MYTHIC" => Some("mythic"),
        _ => None,
    }
}

fn card_name_matches(expected: &str, found: &str) -> bool {
    if found.eq_ignore_ascii_case(expected) {
        return true;
    }
    let exp_low = expected.to_ascii_lowercase();
    let found_low = found.to_ascii_lowercase();
    found_low.split(" // ").next() == Some(exp_low.as_str()) || exp_low.split(" // ").next() == Some(found_low.as_str())
}

async fn normalize_rarity(
    name: &str,
    catalog: Option<&Catalog>,
    set_code: &str,
    card_number: &str,
) -> Result<(String, String, String), String> {
    if is_basic_land_name(name) {
        return Ok(("land".into(), set_code.to_string(), card_number.to_string()));
    }
    let Some(cat) = catalog else {
        return Err("Card catalog is unavailable; cannot verify card rarity.".into());
    };
    if !set_code.is_empty() && !card_number.is_empty() {
        if let Ok(Some((cname, sc, cn, cat_rarity, basic))) = cat.printing(set_code, card_number).await {
            if card_name_matches(name, &cname) {
                if basic {
                    return Ok(("land".into(), sc, cn));
                }
                if let Some(mapped) = map_catalog_rarity(&cat_rarity) {
                    return Ok((mapped.to_string(), sc, cn));
                }
                return Err(format!("Card '{name}' has an unrecognized rarity in the catalog."));
            }
        }
    }
    if let Some(cover) = cat.lookup_card_cover(name).await {
        let sc = cover.get("setCode").and_then(Value::as_str).unwrap_or("");
        let cn = cover.get("cardNumber").and_then(Value::as_str).unwrap_or("");
        if !sc.is_empty() && !cn.is_empty() {
            if let Ok(Some((cname, csc, ccn, cat_rarity, basic))) = cat.printing(sc, cn).await {
                if card_name_matches(name, &cname) {
                    if basic {
                        return Ok(("land".into(), csc, ccn));
                    }
                    if let Some(mapped) = map_catalog_rarity(&cat_rarity) {
                        return Ok((mapped.to_string(), csc, ccn));
                    }
                    return Err(format!("Card '{name}' has an unrecognized rarity in the catalog."));
                }
            }
        }
    }
    let entry = crate::catalog::Entry { name: Some(name.to_string()), set_code: None, number: None };
    if let Ok(views) = cat.lookup(&[Some(entry)]).await {
        if let Some(view) = views.first().filter(|v| v.is_object()) {
            let sc = view.get("expansionSetCode").or_else(|| view.get("setCode")).and_then(Value::as_str).unwrap_or("");
            let cn = view.get("cardNumber").and_then(Value::as_str).unwrap_or("");
            if !sc.is_empty() && !cn.is_empty() {
                if let Ok(Some((cname, csc, ccn, cat_rarity, basic))) = cat.printing(sc, cn).await {
                    if card_name_matches(name, &cname) {
                        if basic {
                            return Ok(("land".into(), csc, ccn));
                        }
                        if let Some(mapped) = map_catalog_rarity(&cat_rarity) {
                            return Ok((mapped.to_string(), csc, ccn));
                        }
                        return Err(format!("Card '{name}' has an unrecognized rarity in the catalog."));
                    }
                }
            }
            if let Some(raw_r) = view.get("rarity").and_then(Value::as_str) {
                let is_basic = view
                    .get("superTypes")
                    .and_then(Value::as_array)
                    .is_some_and(|arr| arr.iter().any(|t| t.as_str().is_some_and(|s| s.eq_ignore_ascii_case("BASIC"))));
                if is_basic {
                    return Ok(("land".into(), sc.to_string(), cn.to_string()));
                }
                if let Some(mapped) = map_catalog_rarity(raw_r) {
                    return Ok((mapped.to_string(), sc.to_string(), cn.to_string()));
                }
            }
        }
    }
    Err(format!("Card '{name}' could not be found in the catalog."))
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

        // League start with real league.json starters & deck listing
        let Outcome::Result(started) = ladder
            .call(
                &alice,
                &req(
                    "leagueStart",
                    vec![json!("standard"), json!(["standard/starter.dck", "standard/act1-skies.dck"])],
                ),
                None,
            )
            .await
        else {
            panic!("expected leagueStart");
        };
        assert_eq!(started["packs"], 6);
        let Outcome::Result(decks) = ladder.call(&alice, &req("leagueDecks", vec![json!("standard")]), None).await
        else {
            panic!("expected decks");
        };
        assert_eq!(decks.as_array().unwrap().len(), 2);
        assert!(decks[0]["cards"].as_i64().unwrap_or(0) > 0);

        // Glicko-2 rating update + ladderState
        ladder.record_ranked_outcome("Alice", "open", "standard", true, 1550.0).await;
        let Outcome::Result(st) =
            ladder.call(&alice, &req("ladderState", vec![json!("standard"), json!("open")]), None).await
        else {
            panic!("expected ladder state");
        };
        assert_eq!(st["won"].as_i64(), Some(1));
        assert_eq!(st["step"].as_i64(), Some(1));
        assert!(!st["fieldMeta"].as_array().unwrap().is_empty());
    }

    #[tokio::test]
    async fn real_bot_roster_matchmaking_rotation_dual_glicko_and_standings() {
        let sessions = SessionManager::in_memory(ServerConfig::default()).await.unwrap();
        let lobby = LobbyManager::in_memory(sessions.clone(), EventManager::new()).await.unwrap();
        let games = GameManager::new(std::env::temp_dir(), sessions.clone(), lobby.clone());
        let solo = SoloManager::in_memory(sessions.clone(), lobby.clone(), games).await.unwrap();
        let cm = crate::career_modes::CareerModesManager::in_memory(sessions.clone()).await.unwrap();
        let ladder = LadderManager::in_memory(sessions.clone(), lobby.clone(), solo)
            .await
            .unwrap()
            .with_career(cm.pool().clone());

        let roster = ladder.roster();
        assert!(roster.is_loaded(), "expected data/ladder/bots.json to be loaded");
        for fmt in ["standard", "pioneer", "modern", "commander", "pauper", "brawl", "legacy"] {
            let bots = roster.bots_for(fmt, "open");
            assert!(!bots.is_empty(), "expected bots for {fmt}");
            for bot in bots {
                let deck = roster.load_bot_deck(bot).unwrap_or_else(|e| panic!("bot {} deck: {e}", bot.id));
                assert!(deck_has_cards(&deck), "bot {} deck should not be empty", bot.id);
            }
        }

        // Blind opponent is sticky until played
        let alice = Caller { user: Some("Alice".into()), connection: 1, ..Caller::default() };
        let Outcome::Result(opp1) =
            ladder.call(&alice, &req("ladderOpponent", vec![json!("standard"), json!("open")]), None).await
        else {
            panic!("expected ladderOpponent");
        };
        assert_eq!(opp1["deckHidden"], json!(true));
        assert_ne!(opp1["botId"], json!("bot-ember-standard"));
        let bot1_id = opp1["botId"].as_str().unwrap().to_string();
        let Outcome::Result(opp2) =
            ladder.call(&alice, &req("ladderOpponent", vec![json!("standard"), json!("open")]), None).await
        else {
            panic!("expected sticky ladderOpponent");
        };
        assert_eq!(opp2["botId"], json!(bot1_id));

        // Play match 1, lose, verify bot & player ratings both update and next pick rotates away
        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        sessions.register_connection(1, "127.0.0.1", tx);
        sessions.call(&alice, &req("connectUser", vec![json!("Alice"), json!(""), json!("s1")])).await;
        let Outcome::Result(lp1) = ladder.call(&alice, &req("ladderPlay", vec![json!("standard")]), None).await else {
            panic!("expected ladderPlay");
        };
        let t1 = lp1["tableId"].as_str().unwrap().to_string();
        let g1 = lp1["gameId"].as_str().unwrap().to_string();
        let bot1_name = lp1["opponent"]["name"].as_str().unwrap().to_string();
        assert_eq!(lp1["opponent"]["botId"], json!(bot1_id));
        let bot1_rating_before = ladder.bot_rating(roster.bot(&bot1_id).unwrap(), "open").await.rating;

        let finished = ladder
            .finish_match(
                &t1,
                &g1,
                Some(&bot1_name),
                &json!({"rated": true, "ladder": true, "queue": "open", "format": "standard"}),
                &[("Alice".into(), true), (bot1_name.clone(), false)],
                7,
            )
            .await;
        assert!(finished);
        let bot1_rating_after = ladder.bot_rating(roster.bot(&bot1_id).unwrap(), "open").await.rating;
        assert!(bot1_rating_after > bot1_rating_before, "bot rating should rise after winning");

        let Outcome::Result(gdeck) = ladder.call(&alice, &req("ladderGameDeck", vec![json!(t1)]), None).await else {
            panic!("expected ladderGameDeck");
        };
        assert!(!gdeck["main"].as_array().unwrap().is_empty());

        let Outcome::Result(res1) = ladder.call(&alice, &req("ladderResult", vec![json!(t1)]), None).await else {
            panic!("expected ladderResult");
        };
        assert_eq!(res1["opponent"]["botId"], json!(bot1_id));
        assert_eq!(res1["status"], json!("lost"));

        // Next pick must rotate to a different bot/deck
        let Outcome::Result(opp_next) =
            ladder.call(&alice, &req("ladderOpponent", vec![json!("standard"), json!("open")]), None).await
        else {
            panic!("expected next ladderOpponent");
        };
        assert_ne!(opp_next["botId"], json!(bot1_id));

        // Mythic standings includes top calibrated bots by default
        let Outcome::Result(standings) =
            ladder.call(&alice, &req("ladderMythicStandings", vec![json!("standard"), json!("open")]), None).await
        else {
            panic!("expected ladderMythicStandings");
        };
        assert!(standings.as_array().unwrap().iter().any(|r| r["bot"] == json!(true)));
    }

    async fn build_test_catalog(entries: &[(&str, &str, &str, &str, &str)]) -> (std::path::PathBuf, Catalog) {
        use sqlx::sqlite::SqliteConnectOptions;
        use sqlx::ConnectOptions;
        let dir = std::env::temp_dir().join(format!("playmat-ladder-cat-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let cat_path = dir.join("catalog.sqlite");
        {
            let mut db =
                SqliteConnectOptions::new().filename(&cat_path).create_if_missing(true).connect().await.unwrap();
            for sql in [
                "CREATE TABLE meta (key TEXT PRIMARY KEY, value BLOB NOT NULL)",
                "INSERT INTO meta (key, value) VALUES ('stamp', X'353A31')",
                "CREATE TABLE printings (id INTEGER PRIMARY KEY, set_code TEXT NOT NULL, card_number TEXT NOT NULL, name TEXT NOT NULL, view BLOB NOT NULL, rarity TEXT NOT NULL, extra_deck INTEGER NOT NULL, mass_land_destruction INTEGER NOT NULL, extra_turn INTEGER NOT NULL, identity INTEGER NOT NULL, commander_flags INTEGER NOT NULL)",
                "CREATE TABLE exact (set_code TEXT NOT NULL, card_number TEXT NOT NULL, printing INTEGER NOT NULL, PRIMARY KEY (set_code, card_number))",
                "CREATE TABLE names (kind INTEGER NOT NULL, query TEXT NOT NULL, position INTEGER NOT NULL, printing INTEGER NOT NULL)",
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
                "INSERT INTO booster_sets VALUES ('FDN', 'Foundations', 1, 1, 1, 1, 0, 8.0, 1)",
                "INSERT INTO results (method, json) VALUES ('getExpansionSets', '[{\"setCode\":\"FDN\",\"name\":\"Foundations\",\"releaseDate\":1731628800000,\"type\":\"CORE\",\"hasBoosters\":true,\"hasBasicLands\":true}]')",
            ] {
                sqlx::query(sql).execute(&mut db).await.unwrap();
            }
            for (idx, (set_code, card_number, name, rarity, supertypes)) in entries.iter().enumerate() {
                let id = (idx + 1) as i64;
                let cn_int = card_number.parse::<i64>().unwrap_or(id);
                sqlx::query(
                    "INSERT INTO printings (id, set_code, card_number, name, view, rarity, extra_deck, mass_land_destruction, extra_turn, identity, commander_flags) \
                     VALUES (?, ?, ?, ?, X'', ?, 0, 0, 0, 0, 0)",
                )
                .bind(id)
                .bind(*set_code)
                .bind(*card_number)
                .bind(*name)
                .bind(*rarity)
                .execute(&mut db)
                .await
                .unwrap();
                sqlx::query("INSERT INTO exact (set_code, card_number, printing) VALUES (?, ?, ?)")
                    .bind(set_code.to_lowercase())
                    .bind(card_number.to_lowercase())
                    .bind(id)
                    .execute(&mut db)
                    .await
                    .unwrap();
                sqlx::query(
                    "INSERT INTO cards (ord, printing, name_rank, name, set_code, card_number, card_number_int, rarity, types, subtypes, supertypes, mana_value, colors, identity, various_art, double_faced, modal_double_faced, search_names, search_rules, search_types) \
                     VALUES (?, ?, 1, ?, ?, ?, ?, ?, 'Creature', '', ?, 2, 0, 0, 0, 0, 0, '', '', '')",
                )
                .bind(id)
                .bind(id)
                .bind(*name)
                .bind(*set_code)
                .bind(*card_number)
                .bind(cn_int)
                .bind(*rarity)
                .bind(*supertypes)
                .execute(&mut db)
                .await
                .unwrap();
            }
        }
        let catalog = Catalog::open(&cat_path).await.unwrap();
        (dir, catalog)
    }

    #[tokio::test]
    async fn ladder_and_league_play_create_real_tables_and_league_state_reads_career_profile() {
        use crate::career_modes::CareerModesManager;
        use crate::session::PushEvent;

        let (cat_dir, catalog) = build_test_catalog(&[
            ("FDN", "146", "Savannah Lions", "RARE", ""),
            ("FDN", "201", "Heartfire Immolator", "UNCOMMON", ""),
            ("FDN", "901", "Unique Test Bolt A", "COMMON", ""),
            ("FDN", "902", "Unique Test Angel B", "UNCOMMON", ""),
            ("FDN", "903", "Unique Test Dragon C", "RARE", ""),
        ])
        .await;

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
        let Outcome::Result(ls) = ladder.call(&alice, &req("leagueState", vec![]), Some(&catalog)).await else {
            panic!("expected leagueState");
        };
        assert_eq!(ls["coins"], 175);
        assert_eq!(ls["packTokens"], 4);
        assert_eq!(ls["wildcards"], json!({"common": 1, "uncommon": 2, "rare": 1, "mythic": 1}));
        assert_eq!(ls["formats"].as_array().unwrap().len(), 5);

        // Start standard League: adds starter cards to career.db `cards` and grants startWildcards
        let Outcome::Result(lstart) = ladder
            .call(
                &alice,
                &req(
                    "leagueStart",
                    vec![json!("standard"), json!(["standard/starter.dck", "standard/act1-skies.dck"])],
                ),
                Some(&catalog),
            )
            .await
        else {
            panic!("expected leagueStart");
        };
        assert_eq!(lstart["packs"], 6);
        let owned_count: i64 =
            sqlx::query_scalar("SELECT COALESCE(SUM(`count`), 0) FROM `cards` WHERE `user` = 'alice'")
                .fetch_one(cm.pool())
                .await
                .unwrap();
        assert!(owned_count > 0, "leagueStart should grant starter cards to collection");

        // Save a League deck with missing cards (forged rarity on Dragon C is ignored) and craft from catalog rarities
        let deck_payload = json!({
            "name": "Red League",
            "cards": [
                {"cardName": "Mountain", "amount": 20},
                {"cardName": "Unique Test Bolt A", "amount": 2, "rarity": "COMMON"},
                {"cardName": "Unique Test Angel B", "amount": 1, "rarity": "COMMON"},
                {"cardName": "Unique Test Dragon C", "amount": 1, "rarity": "COMMON"},
            ],
            "sideboard": [],
        });
        let Outcome::Result(saved) = ladder
            .call(
                &alice,
                &req("leagueSaveDeck", vec![json!(""), json!("Red League"), json!("standard"), deck_payload]),
                Some(&catalog),
            )
            .await
        else {
            panic!("expected leagueSaveDeck");
        };
        let deck_id = saved["id"].as_str().unwrap().to_string();
        assert_eq!(saved["valid"], json!(false));
        assert_eq!(saved["missing"].as_array().unwrap().len(), 3);

        let Outcome::Result(crafted) =
            ladder.call(&alice, &req("leagueCraftMissing", vec![json!(deck_id)]), Some(&catalog)).await
        else {
            panic!("expected leagueCraftMissing");
        };
        assert_eq!(crafted["crafted"], 4);
        assert_eq!(crafted["valid"], json!(true));
        // Started with 1 common + 4 startWildcards = 5 common, 2+3=5 uncommon, 1+1=2 rare, 1+0=1 mythic
        assert_eq!(crafted["coins"], 175);
        assert_eq!(crafted["wildcards"], json!({"common": 3, "uncommon": 4, "rare": 1, "mythic": 1}));

        // leagueOpen spends league tokens first
        let Outcome::Result(opened) =
            ladder.call(&alice, &req("leagueOpen", vec![json!("standard"), json!("FDN")]), Some(&catalog)).await
        else {
            panic!("expected leagueOpen");
        };
        assert_eq!(opened["paidWith"], json!("league"));
        assert_eq!(opened["tokens"], json!(5));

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

        // End the active ranked game so the next queue is allowed
        ladder.finish_match(l_tid, l_gid, Some("Alice"), &json!({"rated": true}), &[("Alice".into(), true)], 5).await;

        // ladderGameDeck exposes the real opponent decklist after the match finishes
        let Outcome::Result(gdeck) = ladder.call(&alice, &req("ladderGameDeck", vec![json!(l_tid)]), None).await else {
            panic!("expected ladderGameDeck");
        };
        assert!(!gdeck["main"].as_array().unwrap().is_empty());

        // leaguePlay creates a real LobbyManager table with the saved League deck
        let Outcome::Result(lgp) =
            ladder.call(&alice, &req("leaguePlay", vec![json!("standard"), json!(deck_id)]), Some(&catalog)).await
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
        let _ = std::fs::remove_dir_all(&cat_dir);
    }

    #[tokio::test]
    async fn ladder_reads_java_standing_rating_games_and_season_zero() {
        let sessions = SessionManager::in_memory(ServerConfig::default()).await.unwrap();
        let lobby = LobbyManager::in_memory(sessions.clone(), EventManager::new()).await.unwrap();
        let games = GameManager::new(std::env::temp_dir(), sessions.clone(), lobby.clone());
        let solo = SoloManager::in_memory(sessions.clone(), lobby.clone(), games).await.unwrap();
        let ladder = LadderManager::in_memory(sessions, lobby, solo).await.unwrap();
        // Pin clock to the fixture's Season 0 timestamp (2026-12-26) so wall-clock season rollovers
        // do not break this Season 0 compatibility test.
        ladder.set_clock_ms(1_798_300_000_000);
        let neri = Caller { user: Some("Neri".into()), connection: 1, ..Caller::default() };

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
        assert_eq!(st["deckStats"][0]["deck"], json!("My Deck"));
        assert_eq!(st["deckStats"][0]["won"], json!(1));
        assert_eq!(st["archetypeStats"][0]["archetype"], json!("aggro"));

        let Outcome::Result(standings) = ladder
            .call(&neri, &req("ladderMythicStandings", vec![json!("standard"), json!("open"), json!(false)]), None)
            .await
        else {
            panic!("expected ladderMythicStandings");
        };
        assert_eq!(standings[0]["name"], json!("neri"));
        assert_eq!(standings[0]["rating"], json!(1719));
        assert_eq!(standings[0]["you"], json!(true));
        assert_eq!(standings[0]["games"], json!(219));

        // Verify Season 1 rollover after 2027-01-01 preserves production rollover behavior
        // and surfaces Season 0 under lastSeason.
        ladder.set_clock_ms(1_798_848_000_000); // 2027-01-02T00:00:00Z
        let Outcome::Result(rolled) =
            ladder.call(&neri, &req("ladderState", vec![json!("standard"), json!("open")]), None).await
        else {
            panic!("expected ladderState after rollover");
        };
        assert_eq!(rolled["season"], json!(1));
        assert_eq!(rolled["seasonName"], json!("Season 2"));
        assert_eq!(rolled["lastSeason"]["season"], json!(0));
        assert_eq!(rolled["lastSeason"]["seasonName"], json!("Season 1"));
    }

    #[tokio::test]
    async fn active_ranked_game_returns_table_and_game_id_and_voids_when_table_gone() {
        let sessions = SessionManager::in_memory(ServerConfig::default()).await.unwrap();
        let lobby = LobbyManager::in_memory(sessions.clone(), EventManager::new()).await.unwrap();
        let games = GameManager::new(std::env::temp_dir(), sessions.clone(), lobby.clone());
        let solo = SoloManager::in_memory(sessions.clone(), lobby.clone(), games).await.unwrap();
        let ladder = LadderManager::in_memory(sessions.clone(), lobby.clone(), solo).await.unwrap();
        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        sessions.register_connection(1, "127.0.0.1", tx);
        let alice = Caller { user: Some("Alice".into()), ip: "127.0.0.1".into(), connection: 1, ..Caller::default() };
        sessions.call(&alice, &req("connectUser", vec![json!("Alice"), json!(""), json!("s1")])).await;

        let Outcome::Result(opened) = ladder.call(&alice, &req("ladderPlay", vec![json!("standard")]), None).await
        else {
            panic!("expected ladderPlay");
        };
        let tid = opened["tableId"].as_str().unwrap().to_string();
        let gid = opened["gameId"].as_str().unwrap().to_string();

        let Outcome::Result(state) =
            ladder.call(&alice, &req("ladderState", vec![json!("standard"), json!("open")]), None).await
        else {
            panic!("expected ladderState");
        };
        assert_eq!(state["playing"], json!(true));
        assert_eq!(state["playingTableId"], json!(tid));
        assert_eq!(state["playingGameId"], json!(gid));

        assert!(lobby.force_remove_table(&tid));
        let Outcome::Result(after) =
            ladder.call(&alice, &req("ladderState", vec![json!("standard"), json!("open")]), None).await
        else {
            panic!("expected ladderState after remove");
        };
        assert_eq!(after["playing"], json!(false));
        assert!(after["playingTableId"].is_null());
        assert!(after["playingGameId"].is_null());
        let status: String = sqlx::query_scalar("SELECT `status` FROM `ladder_games` WHERE `id` = ?")
            .bind(&tid)
            .fetch_one(&ladder.pool)
            .await
            .unwrap();
        assert_eq!(status, "void");
    }

    #[tokio::test]
    async fn security_league_rarity_resolved_strictly_from_catalog() {
        use crate::career_modes::CareerModesManager;

        let (cat_dir, catalog) = build_test_catalog(&[
            ("FDN", "901", "Common Bolt", "COMMON", ""),
            ("FDN", "904", "Mythic Titan", "MYTHIC", ""),
        ])
        .await;
        let sessions = SessionManager::in_memory(ServerConfig::default()).await.unwrap();
        let lobby = LobbyManager::in_memory(sessions.clone(), EventManager::new()).await.unwrap();
        let games = GameManager::new(std::env::temp_dir(), sessions.clone(), lobby.clone());
        let solo = SoloManager::in_memory(sessions.clone(), lobby.clone(), games).await.unwrap();
        let cm = CareerModesManager::in_memory(sessions.clone()).await.unwrap();
        let ladder = LadderManager::in_memory(sessions.clone(), lobby.clone(), solo)
            .await
            .unwrap()
            .with_career(cm.pool().clone());
        let alice = Caller { user: Some("Alice".into()), ip: "127.0.0.1".into(), connection: 1, ..Caller::default() };

        sqlx::query(
            "INSERT INTO `profile` (`user`, `created`, `starter`, `coins`, `wc_common`, `wc_uncommon`, `wc_rare`, `wc_mythic`, `pack_tokens`) \
             VALUES ('alice', 1000, 'red', 100, 4, 0, 0, 0, 0)",
        )
        .execute(cm.pool())
        .await
        .unwrap();

        // leagueStart with career pool and no catalog fails before writing league state
        assert!(matches!(
            ladder
                .call(
                    &alice,
                    &req(
                        "leagueStart",
                        vec![json!("standard"), json!(["standard/starter.dck", "standard/act1-skies.dck"])],
                    ),
                    None,
                )
                .await,
            Outcome::Error { code: INTERNAL_ERROR, .. }
        ));

        // Forged rarity AND forged (setCode, cardNumber) pointing to a common printing still resolves to MYTHIC
        let forged = json!({
            "name": "Forged Mythic",
            "cards": [{"cardName": "Mythic Titan", "setCode": "FDN", "cardNumber": "901", "amount": 1, "rarity": "COMMON"}],
            "sideboard": [],
        });
        let Outcome::Result(saved_mythic) = ladder
            .call(
                &alice,
                &req("leagueSaveDeck", vec![json!(""), json!("Forged Mythic"), json!("standard"), forged]),
                Some(&catalog),
            )
            .await
        else {
            panic!("expected leagueSaveDeck");
        };
        let mythic_id = saved_mythic["id"].as_str().unwrap().to_string();
        assert_eq!(saved_mythic["craft"]["mythic"], json!(1));
        assert_eq!(saved_mythic["craft"]["common"], json!(0));
        assert_eq!(saved_mythic["craft"]["affordable"], json!(false));

        // Missing catalog errors instead of falling back to common
        assert!(matches!(
            ladder.call(&alice, &req("leagueCraftMissing", vec![json!(mythic_id)]), None).await,
            Outcome::Error { code: INTERNAL_ERROR, .. }
        ));

        // With catalog and 0 mythic wildcards, crafting rejects forged mythic
        assert!(matches!(
            ladder.call(&alice, &req("leagueCraftMissing", vec![json!(mythic_id)]), Some(&catalog)).await,
            Outcome::Error { code: INVALID_PARAMS, .. }
        ));

        // Unknown card errors instead of falling back to common
        let unknown_deck = json!({
            "name": "Unknown Deck",
            "cards": [{"cardName": "Totally Fake Card", "amount": 1, "rarity": "COMMON"}],
            "sideboard": [],
        });
        let Outcome::Result(saved_unknown) = ladder
            .call(
                &alice,
                &req("leagueSaveDeck", vec![json!(""), json!("Unknown Deck"), json!("standard"), unknown_deck]),
                Some(&catalog),
            )
            .await
        else {
            panic!("expected leagueSaveDeck");
        };
        let unknown_id = saved_unknown["id"].as_str().unwrap().to_string();
        assert_eq!(saved_unknown["craft"]["unknown"], json!(["Totally Fake Card"]));
        assert_eq!(saved_unknown["craft"]["affordable"], json!(false));
        assert!(matches!(
            ladder.call(&alice, &req("leagueCraftMissing", vec![json!(unknown_id)]), Some(&catalog)).await,
            Outcome::Error { code: INVALID_PARAMS, .. }
        ));

        // Grant 1 mythic wildcard: crafting spends mythic wildcard, not common
        sqlx::query("UPDATE `profile` SET `wc_mythic` = 1 WHERE `user` = 'alice'").execute(cm.pool()).await.unwrap();
        let Outcome::Result(crafted) =
            ladder.call(&alice, &req("leagueCraftMissing", vec![json!(mythic_id)]), Some(&catalog)).await
        else {
            panic!("expected leagueCraftMissing to succeed");
        };
        assert_eq!(crafted["crafted"], json!(1));
        assert_eq!(crafted["wildcards"], json!({"common": 4, "uncommon": 0, "rare": 0, "mythic": 0}));
        let _ = std::fs::remove_dir_all(&cat_dir);
    }

    #[tokio::test]
    async fn security_ladder_play_queue_and_league_deck_validation() {
        let sessions = SessionManager::in_memory(ServerConfig::default()).await.unwrap();
        let lobby = LobbyManager::in_memory(sessions.clone(), EventManager::new()).await.unwrap();
        let games = GameManager::new(std::env::temp_dir(), sessions.clone(), lobby.clone());
        let solo = SoloManager::in_memory(sessions.clone(), lobby.clone(), games).await.unwrap();
        let ladder = LadderManager::in_memory(sessions.clone(), lobby.clone(), solo).await.unwrap();
        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        sessions.register_connection(1, "127.0.0.1", tx);
        let alice = Caller { user: Some("Alice".into()), ip: "127.0.0.1".into(), connection: 1, ..Caller::default() };
        sessions.call(&alice, &req("connectUser", vec![json!("Alice"), json!(""), json!("s1")])).await;

        let inline_deck = json!({"name": "Inline", "cards": [{"cardName": "Mountain", "amount": 60}]});
        for params in [
            vec![json!("standard")],
            vec![json!("standard"), json!("")],
            vec![json!("standard"), inline_deck.clone()],
            vec![json!("standard"), json!("does-not-exist")],
        ] {
            assert!(
                matches!(
                    ladder.call(&alice, &req("leaguePlay", params.clone()), None).await,
                    Outcome::Error { code: INVALID_PARAMS, .. }
                ),
                "leaguePlay must reject {params:?}"
            );
        }

        for bad_queue in [json!("league"), json!("custom"), json!(123)] {
            assert!(
                matches!(
                    ladder
                        .call(
                            &alice,
                            &req("ladderPlay", vec![json!("standard"), inline_deck.clone(), bad_queue.clone()]),
                            None
                        )
                        .await,
                    Outcome::Error { code: INVALID_PARAMS, .. }
                ),
                "ladderPlay must reject queue {bad_queue:?}"
            );
        }

        let Outcome::Result(bo3) =
            ladder.call(&alice, &req("ladderPlay", vec![json!("standard"), inline_deck, json!("bo3")]), None).await
        else {
            panic!("expected ladderPlay bo3 to succeed");
        };
        let tid = bo3["tableId"].as_str().unwrap();
        let table = lobby.table_by_id(tid).unwrap();
        assert_eq!(table.options["queue"], json!("bo3"));
        assert_eq!(table.options["winsNeeded"], json!(2));
    }

    #[tokio::test]
    async fn security_league_rpcs_rejected_when_career_off() {
        let sessions = SessionManager::in_memory(ServerConfig::default()).await.unwrap();
        let lobby = LobbyManager::in_memory(sessions.clone(), EventManager::new()).await.unwrap();
        let games = GameManager::new(std::env::temp_dir(), sessions.clone(), lobby.clone());
        let solo = SoloManager::in_memory(sessions.clone(), lobby.clone(), games).await.unwrap();
        let ladder = LadderManager::in_memory(sessions.clone(), lobby.clone(), solo).await.unwrap();
        let admin = Caller { user: Some("admin".into()), admin: true, ..Caller::default() };
        let alice = Caller { user: Some("Alice".into()), connection: 1, ..Caller::default() };

        assert!(matches!(
            sessions.call(&admin, &req("adminSetSetting", vec![json!("career"), json!("off")])).await,
            Outcome::Result(_)
        ));
        for method in LEAGUE_METHODS {
            assert!(
                matches!(
                    ladder.call(&alice, &req(method, vec![json!("standard")]), None).await,
                    Outcome::Error { code: INVALID_PARAMS, .. }
                ),
                "expected {method} to be rejected when career is off"
            );
        }
        // Non-League ladder RPCs remain available
        assert!(matches!(
            ladder.call(&alice, &req("ladderState", vec![json!("standard"), json!("open")]), None).await,
            Outcome::Result(_)
        ));
    }

    #[test]
    fn career_opponent_label_formats_persona_deck_and_pods() {
        assert_eq!(
            ladder_career_opponent_label("Lord Cassian", Some("The Queen's Court"), &[]),
            "Lord Cassian (The Queen's Court)"
        );
        assert_eq!(ladder_career_opponent_label("Kira", Some("Kira"), &[]), "Kira");
        assert_eq!(ladder_career_opponent_label("Kira", Some("  "), &[]), "Kira");
        assert_eq!(ladder_career_opponent_label("Kira", None, &[]), "Kira");
        assert_eq!(
            ladder_career_opponent_label(
                "Lord Cassian",
                Some("The Queen's Court"),
                &["Lord Cassian".into(), "Sera".into()]
            ),
            "Lord Cassian & Sera"
        );
        assert_eq!(
            ladder_career_opponent_label(
                "Lord Cassian",
                Some("The Queen's Court"),
                &["Lord Cassian".into(), "Sera".into(), "Vex".into()]
            ),
            "Lord Cassian, Sera & Vex"
        );
    }
}
