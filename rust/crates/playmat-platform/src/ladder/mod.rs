//! Career Ranked Ladder, Career League, and Home widget RPCs.
//!
//! Submodules:
//! - `seasons`: 2-month UTC seasons (`2026-11-01` anchor) and `LadderRank` progression
//! - `ratings`: Full Glicko-2 (1v1, 4-player Commander Pod around `0.375` baseline, frozen bot ratings)
//! - `store`: Full `db/ladder.db` schema + safe idempotent migrations
//! - `roster`: Canonical `data/ladder/` loader, decoupled pilots, deterministic flex-slot mutation, `botLooks`
//! - `ghosts`: Opt-in Community Ghost capture, matching, and passive defense rewards + inbox notices
//! - `matchmaker`: 4-layer deck diversity engine, universal Bronze/Silver bracket protection, 3-seat Pod dedupe
//! - `sideboarder`: Rust-native Bo3 `LadderSideboarder` with Game 1 reset + generic tag-based fallback
//! - `rewards`: Split lifetime cosmetics vs recurring Season 2+ climb/season-end rewards + Seasonal Contracts
//! - `analytics`: `fieldMeta`, `deckStats`, `archetypeStats`, `contracts`, `recent`, `mythicStandings`
//! - `queue`: Toggleable Human-First matchmaking queue (`XMAGE_LADDER_QUEUE_WAIT_SECS`, widening Elo, backfill)

pub mod analytics;
pub mod ghosts;
pub mod matchmaker;
pub mod queue;
pub mod ratings;
pub mod rewards;
pub mod roster;
pub mod seasons;
pub mod sideboarder;
pub mod store;

pub use ratings::update_glicko2;

use crate::catalog::Catalog;
use crate::limited::{generate_booster, is_basic_land_name, SeededRng};
use crate::lobby::{LobbyManager, SeatLaunch};
use crate::session::{now_ms, SessionManager};
use crate::solo::SoloManager;
use matchmaker::{pick_opponent, pick_pod_opponents, MatchPick};
use playmat_protocol::handlers::Caller;
use playmat_protocol::jsonrpc::{Outcome, Request, INTERNAL_ERROR, INVALID_PARAMS, METHOD_NOT_FOUND, NOT_AUTHORIZED};
use queue::{EnqueueResult, MatchmakingQueue, QueueTicket};
use ratings::{update_pod_rating, update_rating, GameOutcome, Rating, PLAYER_MIN_RD};
use rewards::{
    pay_completed_contracts, pay_league_climb, pay_ranked_climb, pay_season_end, season_end_payout,
    seasonal_rank_reward,
};
use roster::{fallback_deck_for_format, LadderRoster};
use seasons::{
    after, after_pod, floor_label, label, placement, rank_index, rank_name, Seasons, DAY_MS, MYTHIC_STEP, PIPS, RANKS,
    RANK_STEPS,
};
use serde_json::{json, Map, Value};
use sideboarder::{apply_sideboard, SideboardTracker};
use sqlx::sqlite::{SqliteConnectOptions, SqlitePool, SqlitePoolOptions};
use sqlx::Row;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;
use store::{user_key, user_subject, GameRow, LadderStore, StandingRow};

/// All 22 RPC methods handled by `LadderManager` (3 Home + 8 League + 11 Ladder).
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
    // Ladder (11)
    "ladderState",
    "ladderOpponent",
    "ladderPlay",
    "leaguePlay",
    "ladderResult",
    "ladderGameDeck",
    "ladderMythicStandings",
    "ladderQueueJoin",
    "ladderQueueCancel",
    "ladderPrefsGet",
    "ladderPrefsSet",
];

const HOME_LAYOUT_KEY: &str = "home.layout";
const HOME_MAX_JSON: usize = 8192;
const HOME_MAX_WIDGETS: usize = 24;
const RECENT_GAMES_LIMIT: i64 = 10;

/// Summary emitted by `LadderManager::finish_match` for each human seat so `payouts.rs` /
/// `CareerResultsScreen` can render real opponent persona, badge, and rank/pip movement.
#[derive(Debug, Clone)]
pub struct RankedMatchSummary {
    pub user: String,
    pub table_id: String,
    pub game_id: String,
    pub format: String,
    pub queue: String,
    pub won: bool,
    pub bo3: bool,
    pub pvp: bool,
    pub opponent_id: String,
    pub opponent_name: String,
    pub opponent_avatar: Option<String>,
    pub opponent_colors: Option<String>,
    pub opponent_title: Option<String>,
    pub opponent_cover: Option<Value>,
    pub opponent_kind: String, // "pilot" | "ghost" | "human"
    pub ghost_owner: Option<String>,
    pub ladder_result: Value,
}

#[derive(Debug, Clone)]
struct LiveMatchContext {
    pod: bool,
    human_decks: HashMap<String, (String, Value)>, // user_lc -> (deck_name, deck_json)
    bot_ratings: Vec<Rating>,
    pod_picks: Vec<MatchPick>,
}

pub struct LadderManager {
    store: LadderStore,
    roster: Arc<RwLock<LadderRoster>>,
    sessions: Arc<SessionManager>,
    lobby: Arc<LobbyManager>,
    solo: Arc<SoloManager>,
    career_pool: RwLock<Option<SqlitePool>>,
    solo_db_path: RwLock<Option<PathBuf>>,
    seasons: Seasons,
    queue: MatchmakingQueue,
    sideboarder: SideboardTracker,
    live_matches: Mutex<HashMap<String, LiveMatchContext>>,
    results_cache: Mutex<HashMap<String, Value>>, // keyed by "{table_id}|{user_lc}"
}

impl LadderManager {
    pub async fn open(
        db_path: Option<&Path>,
        sessions: Arc<SessionManager>,
        lobby: Arc<LobbyManager>,
        solo: Arc<SoloManager>,
    ) -> anyhow::Result<Arc<Self>> {
        Self::open_with_dir(db_path, None, sessions, lobby, solo).await
    }

    pub async fn open_with_dir(
        db_path: Option<&Path>,
        ladder_dir: Option<&Path>,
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
        store::migrate(&pool).await?;

        let roster = LadderRoster::load(ladder_dir);
        Ok(Arc::new(Self {
            store: LadderStore::new(pool),
            roster: Arc::new(RwLock::new(roster)),
            sessions,
            lobby,
            solo,
            career_pool: RwLock::new(None),
            solo_db_path: RwLock::new(None),
            seasons: Seasons::from_env(),
            queue: MatchmakingQueue::from_env(),
            sideboarder: SideboardTracker::new(),
            live_matches: Mutex::new(HashMap::new()),
            results_cache: Mutex::new(HashMap::new()),
        }))
    }

    pub async fn in_memory(
        sessions: Arc<SessionManager>,
        lobby: Arc<LobbyManager>,
        solo: Arc<SoloManager>,
    ) -> anyhow::Result<Arc<Self>> {
        Self::open(None, sessions, lobby, solo).await
    }

    /// Attaches the shared `career.db` pool so League & Ranked rewards read and credit real `profile` balances.
    pub fn set_career(&self, pool: SqlitePool) {
        *self.career_pool.write().unwrap() = Some(pool);
    }

    pub fn with_career(self: Arc<Self>, pool: SqlitePool) -> Arc<Self> {
        self.set_career(pool);
        self
    }

    /// Attaches `db/solo.db` path so ghost defense notices write directly into `solo_inbox`.
    pub fn set_solo_db_path(&self, path: Option<PathBuf>) {
        *self.solo_db_path.write().unwrap() = path;
    }

    /// Overrides the ladder asset directory and reloads bots, pilots, playbooks, flex packages, and league config.
    pub fn set_ladder_dir(&self, dir: &Path) {
        let loaded = LadderRoster::load(Some(dir));
        *self.roster.write().unwrap() = loaded;
    }

    pub fn set_queue_wait_secs(&self, secs: u64) {
        self.queue.set_wait_secs(secs);
    }

    pub fn roster_snapshot(&self) -> LadderRoster {
        self.roster.read().unwrap().clone()
    }

    pub fn roster(&self) -> Arc<RwLock<LadderRoster>> {
        self.roster.clone()
    }

    pub fn store(&self) -> &LadderStore {
        &self.store
    }

    pub fn handles(&self, method: &str) -> bool {
        METHODS.contains(&method)
    }

    /// Background queue worker loop (spawned by `playmat-gateway/src/main.rs`).
    pub async fn run_queue_worker(self: Arc<Self>) {
        let mut interval = tokio::time::interval(Duration::from_millis(500));
        loop {
            interval.tick().await;
            self.sweep_queue_once(now_ms()).await;
        }
    }

    /// Processes waiting human-first tickets at `now`: pairs widened matches, backfills expired tickets,
    /// and emits 1-second `LADDER_QUEUE_STATUS` progress ticks.
    pub async fn sweep_queue_once(&self, now: i64) {
        let sweep = self.queue.sweep(now);
        for (user, format, queue, elapsed, wait) in sweep.status_updates {
            self.push_queue_status(&user, "searching", &format, &queue, elapsed, wait);
        }
        for (a, b) in sweep.paired {
            let _ = self.launch_pvp_match(a, b, now).await;
        }
        for ticket in sweep.expired {
            let _ = self.launch_bot_match_from_ticket(ticket, now).await;
        }
    }

    /// Records publicly revealed human cards from a finished Bo3 game (never peeking at hand/library).
    pub fn record_bo3_revealed(&self, table_id: &str, revealed_cards: &[String]) {
        self.sideboarder.record_revealed(table_id, revealed_cards);
    }

    /// Resets every AI seat on a live Bo3 table to its immutable Game 1 `base_deck` and applies
    /// `LadderSideboarder` using publicly revealed human cards. Returns total cards swapped.
    pub fn sideboard_table_bots(&self, table_id: &str, lobby: &LobbyManager) -> usize {
        let revealed = self.sideboarder.revealed_for(table_id);
        let roster = self.roster.read().unwrap();
        let mut total_swapped = 0usize;
        lobby.reset_and_update_ai_decks(table_id, |_seat_idx, base_deck, options| {
            let playbook_id = options.get("aiPlaybook").and_then(Value::as_str);
            let (boarded, _tag, swapped) = apply_sideboard(base_deck, playbook_id, &revealed, &roster.playbooks);
            total_swapped += swapped;
            Some(boarded)
        });
        total_swapped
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
            "leagueSets" => self.rpc_league_sets(caller, p, catalog),
            "leagueOpen" => self.rpc_league_open(caller, p, catalog).await,
            "leagueDecks" => self.rpc_league_decks(caller, p).await,
            "leagueSaveDeck" => self.rpc_league_save_deck(caller, p).await,
            "leagueCraftMissing" => self.rpc_league_craft_missing(caller, p, catalog).await,
            "leagueDeleteDeck" => self.rpc_league_delete_deck(caller, p).await,
            // Ladder (11)
            "ladderState" => self.rpc_ladder_state(caller, p).await,
            "ladderOpponent" => self.rpc_ladder_opponent(caller, p),
            "ladderPlay" => self.rpc_ladder_play(caller, p, "open").await,
            "leaguePlay" => self.rpc_ladder_play(caller, p, "league").await,
            "ladderResult" => self.rpc_ladder_result(caller, p).await,
            "ladderGameDeck" => self.rpc_ladder_game_deck(caller, p).await,
            "ladderMythicStandings" => self.rpc_ladder_mythic_standings(caller, p).await,
            "ladderQueueJoin" => self.rpc_ladder_queue_join(caller, p).await,
            "ladderQueueCancel" => self.rpc_ladder_queue_cancel(caller),
            "ladderPrefsGet" => self.rpc_ladder_prefs_get(caller).await,
            "ladderPrefsSet" => self.rpc_ladder_prefs_set(caller, p).await,
            _ => Outcome::error(METHOD_NOT_FOUND, "Unknown home/league/ladder method"),
        }
    }

    // -------------------------------------------------------------------------
    // Season helpers
    // -------------------------------------------------------------------------

    pub async fn current_season(&self, now: i64) -> i64 {
        self.seasons.index(now).max(self.store.max_season().await)
    }

    pub async fn player_rating(&self, user: &str, format: &str, queue: &str, now: i64) -> Rating {
        match self.store.rating(&user_subject(user), format, queue).await {
            Some(row) => row.rating.with_idle_decay(row.updated, now, PLAYER_MIN_RD),
            None => Rating::start_for_queue(queue),
        }
    }

    /// Rolls a player's previous-season standing into `season` once, placing them per `LadderRank::placement`
    /// and paying season-end rewards for BOTH Open/Bo3/Pod and League.
    pub async fn rollover(&self, user: &str, format: &str, queue: &str, season: i64, now: i64) {
        let ukey = user_key(user);
        if self.store.standing(&ukey, format, queue, season).await.is_some() {
            return;
        }
        let Some(last) = self.store.standing_before(&ukey, format, queue, season).await else {
            return;
        };
        let placed_step = placement(last.step);
        let placed = StandingRow {
            user: ukey.clone(),
            format: format.to_string(),
            queue: queue.to_string(),
            season,
            step: placed_step,
            peak: placed_step,
            streak: 0,
            won: 0,
            lost: 0,
            drew: 0,
            updated: now,
        };
        self.store.put_standing(&placed).await;

        let cpool = self.career_pool.read().unwrap().clone();
        let league_cfg = self.roster.read().unwrap().league.clone();
        let _ =
            pay_season_end(&self.store, cpool.as_ref(), &league_cfg, &ukey, format, queue, last.season, last.peak, now)
                .await;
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
            "SELECT `ended`, `status`, COALESCE(`opponent_name`, `bot`), `queue` FROM `ladder_games` \
             WHERE `user` = ? AND `ended` >= ? ORDER BY `ended` DESC LIMIT 200",
        )
        .bind(user_key(user))
        .bind(since)
        .fetch_all(self.store.pool())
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
        let key = user_key(user);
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
        let league_cfg = self.roster.read().unwrap().league.clone();
        let formats: Vec<String> = if !league_cfg.formats.is_empty() {
            let mut order = Vec::new();
            for preferred in ["standard", "pioneer", "modern", "pauper", "commander", "brawl", "legacy"] {
                if league_cfg.formats.contains_key(preferred) {
                    order.push(preferred.to_string());
                }
            }
            for k in league_cfg.formats.keys() {
                if !order.contains(k) {
                    order.push(k.clone());
                }
            }
            order
        } else {
            ["standard", "pioneer", "modern", "pauper", "commander"].iter().map(|s| (*s).to_string()).collect()
        };

        let rows = sqlx::query("SELECT `format`, `packs` FROM `league_formats` WHERE LOWER(`user`) = ?")
            .bind(user_key(user))
            .fetch_all(self.store.pool())
            .await
            .unwrap_or_default();
        let mut started: HashMap<String, i64> = HashMap::new();
        for r in rows {
            started.insert(r.try_get::<String, _>(0).unwrap_or_default(), r.try_get::<i64, _>(1).unwrap_or(0));
        }
        let decks = self.list_league_decks(user, None).await;
        let format_views: Vec<Value> = formats
            .iter()
            .map(|f| {
                let packs = started.get(f).copied();
                let f_decks: Vec<Value> =
                    decks.iter().filter(|d| d["format"].as_str() == Some(f.as_str())).cloned().collect();
                let cfg = league_cfg.formats.get(f);
                let start_packs = cfg.map(|c| c.packs).unwrap_or(6);
                let starter_count =
                    cfg.map(|c| c.required_starters()).unwrap_or(if f == "commander" || f == "brawl" { 1 } else { 2 });
                let mixed = cfg.map(|c| c.mixed).unwrap_or(f != "standard");
                let starters = self.league_starters_for(f, cfg);
                json!({
                    "format": f,
                    "started": packs.is_some(),
                    "tokens": packs.unwrap_or(0),
                    "packTokens": packs.unwrap_or(0),
                    "decks": f_decks.len(),
                    "deckList": f_decks,
                    "starterCount": starter_count,
                    "startPacks": start_packs,
                    "mixed": mixed,
                    "starters": starters,
                })
            })
            .collect();
        let (coins, wc_common, wc_uncommon, wc_rare, wc_mythic, pack_tokens) = self.read_career_balances(user).await;
        let sw = &league_cfg.start_wildcards;
        Outcome::Result(json!({
            "formats": format_views,
            "first": started.is_empty(),
            "coins": coins,
            "packTokens": pack_tokens,
            "packPrice": 100,
            "startWildcards": {
                "common": sw.get("common").copied().unwrap_or(4),
                "uncommon": sw.get("uncommon").copied().unwrap_or(3),
                "rare": sw.get("rare").copied().unwrap_or(1),
                "mythic": sw.get("mythic").copied().unwrap_or(0),
            },
            "wildcards": {
                "common": wc_common,
                "uncommon": wc_uncommon,
                "rare": wc_rare,
                "mythic": wc_mythic,
            },
        }))
    }

    fn league_starters_for(&self, format: &str, cfg: Option<&roster::LeagueFormatConfig>) -> Value {
        let roster = self.roster.read().unwrap();
        if let Some(c) = cfg {
            if !c.starters.is_empty() {
                let items: Vec<Value> = c
                    .starters
                    .iter()
                    .map(|deck_ref| {
                        let matched = roster.bots.iter().find(|b| b.deck == *deck_ref);
                        let name =
                            matched.map(|b| b.deck_name.clone()).filter(|s| !s.is_empty()).unwrap_or_else(|| {
                                deck_ref
                                    .rsplit('/')
                                    .next()
                                    .unwrap_or(deck_ref)
                                    .trim_end_matches(".dck")
                                    .replace('-', " ")
                            });
                        let colors = matched.map(|b| b.colors.clone()).unwrap_or_else(|| "C".into());
                        let cards = if format == "commander" { 100 } else { 60 };
                        json!({"id": deck_ref, "name": name, "colors": colors, "cards": cards})
                    })
                    .collect();
                return Value::Array(items);
            }
        }
        default_league_starters(format)
    }

    async fn rpc_league_start(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let format = params.first().and_then(Value::as_str).unwrap_or("standard").trim().to_lowercase();
        let starters: Vec<String> = params
            .get(1)
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect())
            .unwrap_or_default();
        if starters.is_empty() {
            return Outcome::error(INVALID_PARAMS, "Choose at least one starter");
        }
        let start_packs = self.roster.read().unwrap().league.formats.get(&format).map(|c| c.packs).unwrap_or(6);
        let now = now_ms();
        let _ = sqlx::query(
            "INSERT OR REPLACE INTO `league_formats` (`user`, `format`, `started`, `packs`, `startedAt`) \
             VALUES (?, ?, 1, ?, ?)",
        )
        .bind(user)
        .bind(&format)
        .bind(start_packs)
        .bind(now)
        .execute(self.store.pool())
        .await;

        let mut created_decks = Vec::new();
        for s in &starters {
            let id = uuid::Uuid::new_v4().to_string();
            let deck = {
                let roster = self.roster.read().unwrap();
                if roster.resolve_deck_file(s).is_some() {
                    roster.load_deck(s, s, &format)
                } else {
                    json!({"name": s, "cards": [], "sideboard": []})
                }
            };
            let dname = deck.get("name").and_then(Value::as_str).filter(|n| !n.is_empty()).unwrap_or(s).to_string();
            let _ = sqlx::query(
                "INSERT INTO `league_decks` (`id`, `user`, `format`, `name`, `deck`, `updatedAt`) \
                 VALUES (?, ?, ?, ?, ?, ?)",
            )
            .bind(&id)
            .bind(user)
            .bind(&format)
            .bind(&dname)
            .bind(deck.to_string())
            .bind(now)
            .execute(self.store.pool())
            .await;
            created_decks
                .push(json!({"id": id, "name": dname, "format": format, "valid": true, "missing": [], "errors": []}));
        }
        Outcome::Result(json!({
            "format": format,
            "packs": start_packs,
            "packTokens": start_packs,
            "decks": created_decks,
            "wildcards": {"common": 4, "uncommon": 3, "rare": 1, "mythic": 0},
            "wildcardsGranted": {"common": 4, "uncommon": 3, "rare": 1, "mythic": 0},
        }))
    }

    fn rpc_league_sets(&self, caller: &Caller, params: &[Value], catalog: Option<&Catalog>) -> Outcome {
        if caller.user.is_none() {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        }
        let format = params.first().and_then(Value::as_str).unwrap_or("standard").to_lowercase();
        let mut sets = Vec::new();
        if matches!(format.as_str(), "pioneer" | "modern" | "pauper" | "commander" | "brawl") {
            sets.push(
                json!({"setCode": "mixed", "code": "mixed", "name": format!("{format} Mixed Pack"), "cardCount": 15}),
            );
        }
        if let Some(cat) = catalog {
            if let Value::Array(arr) = cat.expansion_sets() {
                for s in arr.iter().take(24) {
                    sets.push(json!({
                        "setCode": s["code"],
                        "code": s["code"],
                        "name": s["name"],
                        "releaseDate": s["releaseDate"],
                    }));
                }
            }
        }
        if sets.is_empty() {
            sets.push(json!({"setCode": "FDN", "code": "FDN", "name": "Foundations"}));
            sets.push(json!({"setCode": "DSK", "code": "DSK", "name": "Duskmourn: House of Horror"}));
            sets.push(json!({"setCode": "BLB", "code": "BLB", "name": "Bloomburrow"}));
        }
        Outcome::Result(Value::Array(sets))
    }

    async fn rpc_league_open(&self, caller: &Caller, params: &[Value], catalog: Option<&Catalog>) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let format = params.first().and_then(Value::as_str).unwrap_or("standard").to_lowercase();
        let set_code = params.get(1).and_then(Value::as_str).unwrap_or("FDN");
        let _ = sqlx::query(
            "UPDATE `league_formats` SET `packs` = MAX(0, `packs` - 1) WHERE LOWER(`user`) = ? AND `format` = ?",
        )
        .bind(user_key(user))
        .bind(&format)
        .execute(self.store.pool())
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
            "INSERT OR REPLACE INTO `league_decks` (`id`, `user`, `format`, `name`, `deck`, `updatedAt`) \
             VALUES (?, ?, ?, ?, ?, ?)",
        )
        .bind(&id)
        .bind(user)
        .bind(&format)
        .bind(name)
        .bind(deck.to_string())
        .bind(now)
        .execute(self.store.pool())
        .await;
        Outcome::Result(json!({
            "id": id,
            "name": name,
            "format": format,
            "deck": deck,
            "valid": true,
            "missing": [],
            "illegal": [],
            "errors": [],
            "updatedAt": now,
            "updated": now,
        }))
    }

    async fn rpc_league_craft_missing(&self, caller: &Caller, params: &[Value], catalog: Option<&Catalog>) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let id = params.first().and_then(Value::as_str).unwrap_or("");
        let row = sqlx::query(
            "SELECT `id`, `name`, `format`, `deck`, `updatedAt` FROM `league_decks` WHERE `id` = ? AND LOWER(`user`) = ?",
        )
        .bind(id)
        .bind(user_key(user))
        .fetch_optional(self.store.pool())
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
            let key = user_key(user);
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
            "updatedAt": updated_at,
        }))
    }

    async fn rpc_league_delete_deck(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let id = params.first().and_then(Value::as_str).unwrap_or("");
        let deleted = sqlx::query("DELETE FROM `league_decks` WHERE `id` = ? AND LOWER(`user`) = ?")
            .bind(id)
            .bind(user_key(user))
            .execute(self.store.pool())
            .await
            .map(|r| r.rows_affected() > 0)
            .unwrap_or(false);
        Outcome::Result(Value::Bool(deleted))
    }

    async fn list_league_decks(&self, user: &str, format: Option<&str>) -> Vec<Value> {
        let rows = if let Some(f) = format {
            sqlx::query(
                "SELECT `id`, `name`, `format`, `deck`, `updatedAt` FROM `league_decks` \
                 WHERE LOWER(`user`) = ? AND `format` = ? ORDER BY `updatedAt` DESC",
            )
            .bind(user_key(user))
            .bind(f.to_lowercase())
            .fetch_all(self.store.pool())
            .await
            .unwrap_or_default()
        } else {
            sqlx::query(
                "SELECT `id`, `name`, `format`, `deck`, `updatedAt` FROM `league_decks` \
                 WHERE LOWER(`user`) = ? ORDER BY `updatedAt` DESC",
            )
            .bind(user_key(user))
            .fetch_all(self.store.pool())
            .await
            .unwrap_or_default()
        };
        rows.iter()
            .map(|r| {
                let deck_raw: String = r.try_get(3).unwrap_or_else(|_| "{}".into());
                let parsed = serde_json::from_str::<Value>(&deck_raw).unwrap_or_else(|_| json!({}));
                let card_count: usize = parsed
                    .get("cards")
                    .and_then(Value::as_array)
                    .map(|a| {
                        a.iter()
                            .map(|c| {
                                c.get("amount").or_else(|| c.get("quantity")).and_then(Value::as_u64).unwrap_or(1)
                                    as usize
                            })
                            .sum()
                    })
                    .unwrap_or(0);
                json!({
                    "id": r.try_get::<String, _>(0).unwrap_or_default(),
                    "name": r.try_get::<String, _>(1).unwrap_or_default(),
                    "format": r.try_get::<String, _>(2).unwrap_or_default(),
                    "deck": parsed,
                    "cards": card_count,
                    "valid": true,
                    "missing": [],
                    "illegal": [],
                    "errors": [],
                    "updatedAt": r.try_get::<i64, _>(4).unwrap_or(0),
                    "updated": r.try_get::<i64, _>(4).unwrap_or(0),
                })
            })
            .collect()
    }

    // -------------------------------------------------------------------------
    // Ladder Prefs & Human-First Queue RPCs (4)
    // -------------------------------------------------------------------------

    async fn rpc_ladder_prefs_get(&self, caller: &Caller) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let prefs = self.store.prefs(user).await;
        Outcome::Result(serde_json::to_value(prefs).unwrap_or_else(|_| json!({})))
    }

    async fn rpc_ladder_prefs_set(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let mut prefs = self.store.prefs(user).await;
        if let Some(obj) = params.first().and_then(Value::as_object) {
            if let Some(v) = obj.get("preferHumans").and_then(Value::as_bool) {
                prefs.prefer_humans = v;
            }
            if let Some(v) = obj.get("fastPacing").and_then(Value::as_bool) {
                prefs.fast_pacing = v;
            }
            if let Some(v) = obj.get("shareRankedGhosts").and_then(Value::as_bool) {
                prefs.share_ranked_ghosts = v;
            }
        }
        self.store.put_prefs(user, prefs, now_ms()).await;
        Outcome::Result(serde_json::to_value(prefs).unwrap_or_else(|_| json!({})))
    }

    fn rpc_ladder_queue_cancel(&self, caller: &Caller) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        if let Some(removed) = self.queue.cancel(user) {
            self.push_queue_status(user, "cancelled", &removed.format, &removed.queue, 0, self.queue.wait_secs());
            Outcome::Result(Value::Bool(true))
        } else {
            Outcome::Result(Value::Bool(false))
        }
    }

    async fn rpc_ladder_queue_join(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let format = params.first().and_then(Value::as_str).unwrap_or("standard").trim().to_lowercase();
        let queue = params
            .get(2)
            .and_then(Value::as_str)
            .map(|s| s.trim().to_lowercase())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "open".into());
        let opts = params.get(3).and_then(Value::as_object);
        let prefs = self.store.prefs(user).await;
        let prefer_humans =
            opts.and_then(|o| o.get("preferHumans")).and_then(Value::as_bool).unwrap_or(prefs.prefer_humans);
        let fast_pacing = opts.and_then(|o| o.get("fastPacing")).and_then(Value::as_bool).unwrap_or(prefs.fast_pacing);
        let pod_opt = opts.and_then(|o| o.get("pod")).and_then(Value::as_bool).unwrap_or(false);
        let pod = (queue == "pod" || (queue == "league" && pod_opt)) && format == "commander";

        let player_deck = match self.resolve_player_deck(user, &format, &queue, params.get(1)).await {
            Ok(d) => d,
            Err(err) => return Outcome::error(INVALID_PARAMS, err),
        };
        let deck_name = deck_display_name(&player_deck);
        let now = now_ms();

        // Instant bot match when preferHumans == false or 4-player Commander Pod
        if !prefer_humans || pod {
            return match self.launch_bot_match(user, &format, &queue, pod, player_deck, fast_pacing, now).await {
                Ok(m) => Outcome::Result(json!({
                    "queued": false,
                    "waitSecs": 0,
                    "match": m,
                })),
                Err(e) => Outcome::error(INVALID_PARAMS, e),
            };
        }

        let rating = self.player_rating(user, &format, &queue, now).await.rating;
        let ticket = QueueTicket {
            user: user.to_string(),
            format: format.clone(),
            queue: queue.clone(),
            deck: player_deck,
            deck_name,
            rating,
            fast_pacing,
            enqueued_at_ms: now,
            last_status_sec: 0,
        };
        match self.queue.enqueue(ticket, now) {
            EnqueueResult::Paired(a, b) => match self.launch_pvp_match(a, b, now).await {
                Ok(match_for_caller) => Outcome::Result(json!({
                    "queued": false,
                    "waitSecs": 0,
                    "match": match_for_caller,
                })),
                Err(e) => Outcome::error(INVALID_PARAMS, e),
            },
            EnqueueResult::Queued { wait_secs } => {
                self.push_queue_status(user, "searching", &format, &queue, 0, wait_secs);
                Outcome::Result(json!({
                    "queued": true,
                    "waitSecs": wait_secs,
                    "format": format,
                    "queue": queue,
                }))
            }
        }
    }

    // -------------------------------------------------------------------------
    // Core Ladder RPCs (7)
    // -------------------------------------------------------------------------

    async fn rpc_ladder_state(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let format = params.first().and_then(Value::as_str).unwrap_or("standard").trim().to_lowercase();
        let queue = params.get(1).and_then(Value::as_str).unwrap_or("open").trim().to_lowercase();
        let now = now_ms();
        let season = self.current_season(now).await;
        self.rollover(user, &format, &queue, season, now).await;

        let standing = self.store.standing(user, &format, &queue, season).await;
        let (step, peak_step, streak, won, lost, drew) = match &standing {
            Some(s) => (s.step, s.peak, s.streak, s.won, s.lost, s.drew),
            None => (0, 0, 0, 0, 0, 0),
        };
        let rating =
            if format == "limited" { 1200.0 } else { self.player_rating(user, &format, &queue, now).await.rating };

        // Check active playing game (void stale rows whose lobby table is gone)
        let mut playing_table_id: Option<String> = None;
        let mut playing_game_id: Option<String> = None;
        if let Some(active) = self.store.active_playing_for_user(user).await {
            if !active.id.is_empty() && self.lobby.table_for_game(&active.id).is_some() {
                playing_game_id = Some(active.id.clone());
                if !active.table_id.is_empty() {
                    playing_table_id = Some(active.table_id.clone());
                }
            } else {
                self.store.void_game(&active.id, now).await;
            }
        }

        let season_games = self.store.season_games(user, &format, &queue, season).await;
        let recent_rows = self.store.games_recent(user, &format, &queue, RECENT_GAMES_LIMIT).await;
        let all_standings = self.store.standings(user, &format, &queue).await;
        let prefs = self.store.prefs(user).await;

        let (formats, season_analytics, field_meta, recent_json, past_seasons, last_season, season_end_preview) = {
            let roster = self.roster.read().unwrap();
            let fmts = roster.formats();
            let sa = analytics::compute_season_analytics(&roster, &season_games);
            let fm = analytics::build_field_meta(&roster, &format, &queue, rating, step, &sa.arch_record_map);
            let rec = analytics::build_recent_games(&roster, &recent_rows);
            let (ps, ls) = analytics::build_past_seasons(&roster, &all_standings, season, &queue);
            let sep = season_end_payout(&queue, peak_step, &roster.league);
            (fmts, sa, fm, rec, ps, ls, sep)
        };

        let contracts_json = analytics::build_contracts_json(
            &self.store,
            user,
            &format,
            &queue,
            season,
            &season_analytics.contract_progress,
        )
        .await;

        let r_idx = rank_index(step);
        let promotion_next = step < MYTHIC_STEP && (step + 1) >= ((r_idx as i64) + 1) * RANK_STEPS;
        let next_rank = if step < MYTHIC_STEP { Some(RANKS[(r_idx + 1).min(5)]) } else { None };
        let (next_reward_coins, next_reward_tokens, next_reward_packs) =
            next_rank.map(seasonal_rank_reward).unwrap_or((0, 0, 0));

        let season_ends = self.seasons.ends_at(season.max(self.seasons.index(now)));
        let days_left = self.seasons.days_left(season.max(self.seasons.index(now)), now);

        Outcome::Result(json!({
            "formats": formats,
            "format": format,
            "queue": queue,
            "rank": rank_name(step),
            "tier": seasons::tier(step),
            "pips": seasons::pips(step),
            "pipsPerTier": PIPS,
            "step": step,
            "mythicStep": MYTHIC_STEP,
            "label": label(step),
            "peakStep": peak_step,
            "peakLabel": label(peak_step),
            "streak": streak,
            "won": won,
            "lost": lost,
            "drew": drew,
            "mythicRating": if step >= MYTHIC_STEP && format != "limited" { json!(rating.round() as i64) } else { Value::Null },
            "playing": playing_game_id.is_some(),
            "playingTableId": playing_table_id,
            "playingGameId": playing_game_id,
            "recent": recent_json,
            "season": season,
            "seasonName": Seasons::name(season),
            "seasonEnds": season_ends,
            "seasonDaysLeft": days_left,
            "lastSeason": last_season,
            "seasons": past_seasons,
            "promotionNext": promotion_next,
            "promotionTarget": next_rank.unwrap_or("mythic"),
            "floorLabel": floor_label(step),
            "nextRewardRank": next_rank,
            "nextRewardToken": next_reward_tokens > 0,
            "nextRewardCoins": next_reward_coins,
            "nextRewardPacks": next_reward_packs,
            "seasonEndPreview": {
                "coins": season_end_preview.coins,
                "tokens": season_end_preview.tokens,
                "packs": season_end_preview.packs,
                "mythicWildcards": season_end_preview.mythic_wildcards,
            },
            "prefs": prefs,
            "fieldMeta": field_meta,
            "deckStats": season_analytics.deck_stats,
            "archetypeStats": season_analytics.archetype_stats,
            "contracts": contracts_json,
        }))
    }

    /// Blind reveal: never leaks a pre-queue bot persona or deck identity before match launch.
    fn rpc_ladder_opponent(&self, caller: &Caller, _params: &[Value]) -> Outcome {
        if caller.user.is_none() {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        }
        Outcome::Result(json!({
            "botId": "",
            "name": "",
            "deckHidden": true,
            "opponentKind": "pilot",
            "keyCards": [],
        }))
    }

    async fn rpc_ladder_play(&self, caller: &Caller, params: &[Value], default_queue: &str) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let format = params.first().and_then(Value::as_str).unwrap_or("standard").trim().to_lowercase();
        let prefs = self.store.prefs(user).await;

        let (queue, pod, fast_pacing, player_deck) = if default_queue == "league" {
            let pod = params.get(2).and_then(Value::as_bool).unwrap_or(false) && format == "commander";
            let opts = params.get(3).and_then(Value::as_object);
            let fast = opts.and_then(|o| o.get("fastPacing")).and_then(Value::as_bool).unwrap_or(prefs.fast_pacing);
            let deck = match self.resolve_player_deck(user, &format, "league", params.get(1)).await {
                Ok(d) => d,
                Err(e) => return Outcome::error(INVALID_PARAMS, e),
            };
            ("league".to_string(), pod, fast, deck)
        } else {
            let q = params
                .get(2)
                .and_then(Value::as_str)
                .map(|s| s.trim().to_lowercase())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| default_queue.to_string());
            let pod = q == "pod" && format == "commander";
            let opts = params.get(3).and_then(Value::as_object);
            let fast = opts.and_then(|o| o.get("fastPacing")).and_then(Value::as_bool).unwrap_or(prefs.fast_pacing);
            let deck = match self.resolve_player_deck(user, &format, &q, params.get(1)).await {
                Ok(d) => d,
                Err(e) => return Outcome::error(INVALID_PARAMS, e),
            };
            (q, pod, fast, deck)
        };

        let now = now_ms();
        match self.launch_bot_match(user, &format, &queue, pod, player_deck, fast_pacing, now).await {
            Ok(m) => Outcome::Result(m),
            Err(e) => Outcome::error(INVALID_PARAMS, e),
        }
    }

    async fn rpc_ladder_result(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let table_id = params.first().and_then(Value::as_str).unwrap_or("");
        let cache_key = format!("{table_id}|{}", user_key(user));
        if let Some(cached) = self.results_cache.lock().unwrap().get(&cache_key).cloned() {
            return Outcome::Result(cached);
        }
        let Some(row) = self.store.game_for_user(table_id, user).await else {
            return Outcome::Result(Value::Null);
        };
        if row.status == "playing" {
            return Outcome::Result(Value::Null);
        }
        let roster = self.roster.read().unwrap();
        let opp = analytics::opponent_view_from_game_row(&roster, &row);
        let step_before = row.step_before.unwrap_or(0);
        let step_after = row.step_after.unwrap_or(step_before);
        let mut out = json!({
            "tableId": if row.table_id.is_empty() { &row.id } else { &row.table_id },
            "format": row.format,
            "queue": row.queue,
            "status": row.status,
            "opponent": opp,
            "opponentKind": row.opponent_kind,
            "placement": row.placement,
            "stepBefore": step_before,
            "stepAfter": step_after,
            "labelBefore": label(step_before),
            "labelAfter": label(step_after),
            "delta": step_after - step_before,
            "bonus": (step_after - step_before) >= 2 && row.placement.is_none(),
            "streak": 0,
            "reached": [],
            "cosmetics": [],
            "tokens": 0,
            "packs": 0,
            "coins": 0,
            "wildcards": {},
            "mythicRating": if step_after >= MYTHIC_STEP { row.rating_after.map(|r| r.round() as i64) } else { None },
        });
        if let Some(owner) = &row.ghost_owner {
            out["ghostOwner"] = json!(owner);
        }
        Outcome::Result(out)
    }

    async fn rpc_ladder_game_deck(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let game_id = params.first().and_then(Value::as_str).unwrap_or("");
        let seat_arg = params.get(1);
        let Some(row) = self.store.game_for_user(game_id, user).await else {
            return Outcome::error(INVALID_PARAMS, "Ranked game not found");
        };
        if row.status == "playing" || row.status == "void" {
            return Outcome::Result(Value::Null);
        }

        // Check for Commander Pod multi-seat decks stored in `pod_bots`
        if let Some(raw_pod) = row.pod_bots.as_deref() {
            if let Ok(Value::Array(items)) = serde_json::from_str::<Value>(raw_pod) {
                if !items.is_empty() {
                    let pod_decks: Vec<Value> = items
                        .iter()
                        .map(|item| {
                            let opp = &item["opponent"];
                            let deck = &item["deck"];
                            let mut entry = json!({
                                "gameId": row.id,
                                "botId": opp["botId"].as_str().unwrap_or(""),
                                "opponentName": opp["name"].as_str().unwrap_or(""),
                                "deckName": opp["deckName"].as_str().unwrap_or(""),
                                "archetype": opp["archetype"].as_str().unwrap_or("midrange"),
                                "colors": opp["colors"].as_str().unwrap_or(""),
                                "tagline": opp["tagline"].as_str().unwrap_or(""),
                                "opponentKind": opp["opponentKind"].as_str().unwrap_or("pilot"),
                                "main": summarize_deck_field(deck, "cards"),
                                "sideboard": summarize_deck_field(deck, "sideboard"),
                                "commanders": summarize_deck_field(deck, "commanders"),
                            });
                            if let Some(owner) = opp.get("ghostOwner").and_then(Value::as_str) {
                                entry["ghostOwner"] = json!(owner);
                            }
                            entry
                        })
                        .collect();

                    let selected_idx = match seat_arg {
                        Some(Value::Number(n)) => n.as_u64().unwrap_or(0) as usize,
                        Some(Value::String(bid)) => {
                            pod_decks.iter().position(|d| d["botId"].as_str() == Some(bid.as_str())).unwrap_or(0)
                        }
                        _ => 0,
                    };
                    let mut primary =
                        pod_decks.get(selected_idx).or_else(|| pod_decks.first()).cloned().unwrap_or_else(|| json!({}));
                    if let Some(obj) = primary.as_object_mut() {
                        obj.insert("podDecks".into(), Value::Array(pod_decks));
                    }
                    return Outcome::Result(primary);
                }
            }
        }

        let roster = self.roster.read().unwrap();
        let opp = analytics::opponent_view_from_game_row(&roster, &row);
        let bot_deck: Value = row
            .bot_deck
            .as_deref()
            .and_then(|s| serde_json::from_str::<Value>(s).ok())
            .filter(|v| v.is_object())
            .unwrap_or_else(|| {
                if let Some(b) = roster.bot(&row.bot) {
                    roster.load_deck(&b.deck, &b.deck_name, &b.format)
                } else {
                    json!({"cards": [], "sideboard": []})
                }
            });
        let mut out = json!({
            "gameId": row.id,
            "botId": row.bot,
            "opponentName": opp["name"].as_str().or(row.opponent_name.as_deref()).unwrap_or(""),
            "deckName": opp["deckName"].as_str().unwrap_or(""),
            "archetype": opp["archetype"].as_str().or(row.bot_archetype.as_deref()).unwrap_or("midrange"),
            "colors": opp["colors"].as_str().unwrap_or(""),
            "tagline": opp["tagline"].as_str().unwrap_or(""),
            "opponentKind": row.opponent_kind,
            "main": summarize_deck_field(&bot_deck, "cards"),
            "sideboard": summarize_deck_field(&bot_deck, "sideboard"),
            "commanders": summarize_deck_field(&bot_deck, "commanders"),
        });
        if let Some(owner) = &row.ghost_owner {
            out["ghostOwner"] = json!(owner);
        }
        Outcome::Result(out)
    }

    async fn rpc_ladder_mythic_standings(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let format = params.first().and_then(Value::as_str).unwrap_or("standard").trim().to_lowercase();
        let queue = params.get(1).and_then(Value::as_str).unwrap_or("open").trim().to_lowercase();
        let include_bots = params.get(2).and_then(Value::as_bool).unwrap_or(true);
        let season = self.current_season(now_ms()).await;
        let roster = self.roster_snapshot();
        let rows =
            analytics::build_mythic_standings(&self.store, &roster, user, &format, &queue, season, include_bots).await;
        Outcome::Result(Value::Array(rows))
    }

    // -------------------------------------------------------------------------
    // Match Launch Helpers (Bot/Ghost 1v1, Commander Pod, PvP Human vs Human)
    // -------------------------------------------------------------------------

    async fn resolve_player_deck(
        &self,
        user: &str,
        format: &str,
        queue: &str,
        deck_param: Option<&Value>,
    ) -> Result<Value, String> {
        if queue == "league" {
            match deck_param {
                Some(Value::String(deck_id)) if !deck_id.trim().is_empty() => {
                    let row: Option<(String, String)> = sqlx::query_as(
                        "SELECT `name`, `deck` FROM `league_decks` WHERE `id` = ? AND LOWER(`user`) = ?",
                    )
                    .bind(deck_id)
                    .bind(user_key(user))
                    .fetch_optional(self.store.pool())
                    .await
                    .ok()
                    .flatten();
                    match row {
                        Some((dname, raw)) => {
                            let mut parsed = serde_json::from_str::<Value>(&raw).unwrap_or_else(|_| json!({}));
                            if deck_has_cards(&parsed) {
                                if parsed.get("name").and_then(Value::as_str).is_none_or(|s| s.trim().is_empty()) {
                                    parsed["name"] = json!(dname);
                                }
                                Ok(parsed)
                            } else {
                                Ok(fallback_deck_for_format(format, &dname))
                            }
                        }
                        None => Err("League deck not found".into()),
                    }
                }
                Some(v) if deck_has_cards(v) => Ok(v.clone()),
                _ => Ok(fallback_deck_for_format(format, "League Deck")),
            }
        } else {
            match deck_param {
                Some(v) if deck_has_cards(v) => Ok(v.clone()),
                _ => Ok(fallback_deck_for_format(format, "Ranked Deck")),
            }
        }
    }

    fn push_queue_status(&self, user: &str, state: &str, format: &str, queue: &str, elapsed_secs: u64, wait_secs: u64) {
        self.sessions.push_to_user(
            user,
            json!({
                "method": "LADDER_QUEUE_STATUS",
                "objectId": "ladder",
                "data": {
                    "state": state,
                    "format": format,
                    "queue": queue,
                    "elapsedSecs": elapsed_secs,
                    "waitSecs": wait_secs,
                }
            }),
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn push_match_found(
        &self,
        user: &str,
        table_id: &str,
        game_id: &str,
        format: &str,
        queue: &str,
        opponent: &Value,
        pod_opponents: Option<&[Value]>,
        opponent_kind: &str,
        ghost_owner: Option<&str>,
    ) {
        let mut data = json!({
            "tableId": table_id,
            "gameId": game_id,
            "format": format,
            "queue": queue,
            "opponent": opponent,
            "opponentKind": opponent_kind,
            "warm": [],
        });
        if let Some(pods) = pod_opponents {
            data["podOpponents"] = json!(pods);
        }
        if let Some(owner) = ghost_owner {
            data["ghostOwner"] = json!(owner);
        }
        self.sessions.push_to_user(
            user,
            json!({
                "method": "LADDER_MATCH_FOUND",
                "objectId": table_id,
                "data": data,
            }),
        );
    }

    async fn launch_bot_match_from_ticket(&self, ticket: QueueTicket, now: i64) -> Result<Value, String> {
        let pod = ticket.queue == "pod" && ticket.format == "commander";
        let elapsed = ((now - ticket.enqueued_at_ms).max(0) as u64) / 1000;
        self.push_queue_status(&ticket.user, "matched", &ticket.format, &ticket.queue, elapsed, self.queue.wait_secs());
        self.launch_bot_match(&ticket.user, &ticket.format, &ticket.queue, pod, ticket.deck, ticket.fast_pacing, now)
            .await
    }

    #[allow(clippy::too_many_arguments)]
    async fn launch_bot_match(
        &self,
        user: &str,
        format: &str,
        queue: &str,
        pod: bool,
        player_deck: Value,
        fast_pacing: bool,
        now: i64,
    ) -> Result<Value, String> {
        let season = self.current_season(now).await;
        self.rollover(user, format, queue, season, now).await;

        let standing = self.store.standing(user, format, queue, season).await;
        let step = standing.as_ref().map(|s| s.step).unwrap_or(0);
        let player_rating = self.player_rating(user, format, queue, now).await.rating;
        let recent = self.store.finished_games(user, format, queue, 20).await;
        let ghosts = if pod { Vec::new() } else { self.store.ghosts_for_format(format, user).await };

        let seed = (now as u64) ^ hash_str(user) ^ hash_str(format) ^ hash_str(queue);
        let (primary_pick, pod_picks) = {
            let roster = self.roster.read().unwrap();
            if pod {
                let picks = pick_pod_opponents(&roster, format, queue, player_rating, step, &recent, seed);
                if picks.is_empty() {
                    return Err(format!("No Commander Pod opponents available for {format}"));
                }
                (picks[0].clone(), picks)
            } else {
                let pick = pick_opponent(&roster, format, queue, player_rating, step, &recent, &ghosts, seed)
                    .ok_or_else(|| format!("No ladder opponents available for {format}"))?;
                (pick, Vec::new())
            }
        };

        let is_commander = format == "commander";
        let is_brawl = format == "brawl";
        let wins_needed = if queue == "bo3" { 2u64 } else { 1u64 };
        let player_deck_name = deck_display_name(&player_deck);

        let mut seats = vec![SeatLaunch {
            name: user.to_string(),
            player_type: "HUMAN".into(),
            skill: 6,
            deck: player_deck.clone(),
        }];
        let mut bot_looks_map = Map::new();
        let mut bot_ratings = Vec::new();

        let (opp_json, pod_opp_views, pod_bots_stored) = if pod {
            let mut views = Vec::new();
            let mut stored_entries = Vec::new();
            for p in &pod_picks {
                let bname = if p.persona.name.is_empty() { p.deck_name.clone() } else { p.persona.name.clone() };
                seats.push(SeatLaunch {
                    name: bname.clone(),
                    player_type: "COMPUTER_MAD".into(),
                    skill: p.skill.clamp(1, 10),
                    deck: p.deck.clone(),
                });
                bot_looks_map.insert(bname, p.user_data());
                bot_ratings.push(Rating::new(p.rating, p.rd, ratings::START_VOLATILITY));
                let ov = p.opponent_view();
                stored_entries.push(json!({"botId": p.bot_id, "opponent": ov, "deck": p.deck}));
                views.push(ov);
            }
            (views[0].clone(), Some(views), Some(Value::Array(stored_entries).to_string()))
        } else {
            let bname = if primary_pick.persona.name.is_empty() {
                primary_pick.deck_name.clone()
            } else {
                primary_pick.persona.name.clone()
            };
            seats.push(SeatLaunch {
                name: bname.clone(),
                player_type: "COMPUTER_MAD".into(),
                skill: primary_pick.skill.clamp(1, 10),
                deck: primary_pick.deck.clone(),
            });
            bot_looks_map.insert(bname, primary_pick.user_data());
            bot_ratings.push(Rating::new(primary_pick.rating, primary_pick.rd, ratings::START_VOLATILITY));
            (primary_pick.opponent_view(), None, None)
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
        let deck_type = format_to_deck_type(format);
        let starting_life = if is_commander {
            40
        } else if is_brawl {
            25
        } else {
            20
        };
        let opp_name = opp_json["name"].as_str().unwrap_or("Arena Challenger").to_string();
        let table_name = format!("Ranked {format} ({queue}): {user} vs {opp_name}");

        let mut options = json!({
            "rated": true,
            "ladder": true,
            "queue": queue,
            "format": format,
            "winsNeeded": wins_needed,
            "startingLife": starting_life,
            "rollbackTurnsAllowed": false,
            "aiSkill": primary_pick.skill.clamp(1, 10),
            "botPacing": if fast_pacing { "fast" } else { "natural" },
            "smartConcede": !pod,
            "botEmotes": true,
            "botLooks": Value::Object(bot_looks_map),
            "noAdvice": "Ranked games do not allow hints.",
            "noPractice": "Ranked games do not allow practice tools.",
            "career": {
                "user": user,
                "kind": if queue == "league" { "league" } else { "ladder" },
                "opponent": primary_pick.bot_id,
                "opponentName": opp_name,
                "opponentAvatar": primary_pick.persona.avatar,
                "opponentColors": primary_pick.colors,
                "opponentTitle": primary_pick.persona.title,
                "opponentKind": primary_pick.opponent_kind,
                "ghostOwner": primary_pick.ghost_owner,
                "queue": queue,
                "format": format,
                "bo3": wins_needed > 1,
                "pvp": false,
                "tier": 2,
            },
        });
        if let Some(pin) = primary_pick.ai_pin.as_deref().filter(|s| !s.is_empty()) {
            options["aiPin"] = json!(pin);
        }
        if let Some(pb) = primary_pick.ai_playbook.as_deref().filter(|s| !s.is_empty()) {
            options["aiPlaybook"] = json!(pb);
        }

        let (table_id, game_id) =
            self.lobby.create_and_start_match(user, &table_name, game_type, deck_type, options, seats)?;

        self.push_match_found(
            user,
            &table_id,
            &game_id,
            format,
            queue,
            &opp_json,
            pod_opp_views.as_deref(),
            &primary_pick.opponent_kind,
            primary_pick.ghost_owner.as_deref(),
        );

        let game_row = GameRow {
            id: game_id.clone(),
            table_id: table_id.clone(),
            user: user_key(user),
            format: format.to_string(),
            queue: queue.to_string(),
            season,
            bot: primary_pick.bot_id.clone(),
            deck: player_deck_name.clone(),
            status: "playing".into(),
            started: now,
            ended: None,
            step_before: Some(step),
            step_after: None,
            rating_before: Some(player_rating),
            rating_after: None,
            engine: Some("rust".into()),
            bot_deck: Some(primary_pick.deck.to_string()),
            bot_deck_variant: primary_pick.deck_variant.clone(),
            bot_archetype: Some(primary_pick.archetype.clone()),
            turns: None,
            game_score: None,
            pod_bots: pod_bots_stored,
            opponent_kind: primary_pick.opponent_kind.clone(),
            opponent_name: Some(opp_name),
            ghost_owner: primary_pick.ghost_owner.clone(),
            placement: None,
            pilot_json: Some(opp_json.to_string()),
        };
        self.store.start_game(&game_row).await;

        let mut human_decks = HashMap::new();
        human_decks.insert(user_key(user), (player_deck_name, player_deck));
        self.live_matches
            .lock()
            .unwrap()
            .insert(table_id.clone(), LiveMatchContext { pod, human_decks, bot_ratings, pod_picks });

        Ok(json!({
            "tableId": table_id,
            "gameId": game_id,
            "opponent": opp_json,
            "podOpponents": pod_opp_views.map(Value::Array).unwrap_or(Value::Null),
            "opponentKind": opp_json["opponentKind"],
            "warm": [],
        }))
    }

    async fn launch_pvp_match(&self, a: QueueTicket, b: QueueTicket, now: i64) -> Result<Value, String> {
        let format = a.format.clone();
        let queue = a.queue.clone();
        let season = self.current_season(now).await;
        self.rollover(&a.user, &format, &queue, season, now).await;
        self.rollover(&b.user, &format, &queue, season, now).await;

        let is_commander = format == "commander";
        let is_brawl = format == "brawl";
        let wins_needed = if queue == "bo3" { 2u64 } else { 1u64 };
        let game_type = if is_commander {
            "Commander Two Player Duel"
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

        let table_name = format!("Ranked {format} ({queue}): {} vs {}", a.user, b.user);
        let options = json!({
            "rated": true,
            "ladder": true,
            "pvp": true,
            "queue": queue,
            "format": format,
            "winsNeeded": wins_needed,
            "startingLife": starting_life,
            "rollbackTurnsAllowed": false,
            "noAdvice": "Ranked games do not allow hints.",
            "noPractice": "Ranked games do not allow practice tools.",
            "career": {
                "user": a.user,
                "kind": if queue == "league" { "league" } else { "ladder" },
                "opponent": b.user,
                "opponentName": b.user,
                "opponentKind": "human",
                "queue": queue,
                "format": format,
                "bo3": wins_needed > 1,
                "pvp": true,
                "tier": 2,
            },
        });
        let seats = vec![
            SeatLaunch { name: a.user.clone(), player_type: "HUMAN".into(), skill: 6, deck: a.deck.clone() },
            SeatLaunch { name: b.user.clone(), player_type: "HUMAN".into(), skill: 6, deck: b.deck.clone() },
        ];
        let (table_id, game_id) =
            self.lobby.create_and_start_match(&a.user, &table_name, game_type, deck_type, options, seats)?;

        let make_human_opp = |other: &QueueTicket| {
            let ud = self.sessions.user_data_of(&other.user);
            json!({
                "botId": format!("human:{}", user_key(&other.user)),
                "name": other.user,
                "avatar": ud.get("avatar").cloned().unwrap_or(Value::Null),
                "sleeve": ud.get("sleeve").cloned().unwrap_or(Value::Null),
                "playmat": ud.get("playmat").cloned().unwrap_or(Value::Null),
                "frame": ud.get("frame").cloned().unwrap_or(Value::Null),
                "title": ud.get("title").cloned().unwrap_or(Value::Null),
                "deckName": "",
                "archetype": "midrange",
                "opponentKind": "human",
                "deckHidden": true,
            })
        };
        let opp_for_a = make_human_opp(&b);
        let opp_for_b = make_human_opp(&a);

        let wait = self.queue.wait_secs();
        self.push_queue_status(
            &a.user,
            "matched",
            &format,
            &queue,
            ((now - a.enqueued_at_ms).max(0) as u64) / 1000,
            wait,
        );
        self.push_queue_status(
            &b.user,
            "matched",
            &format,
            &queue,
            ((now - b.enqueued_at_ms).max(0) as u64) / 1000,
            wait,
        );
        self.push_match_found(&a.user, &table_id, &game_id, &format, &queue, &opp_for_a, None, "human", None);
        self.push_match_found(&b.user, &table_id, &game_id, &format, &queue, &opp_for_b, None, "human", None);

        let step_a = self.store.standing(&a.user, &format, &queue, season).await.map(|s| s.step).unwrap_or(0);
        let step_b = self.store.standing(&b.user, &format, &queue, season).await.map(|s| s.step).unwrap_or(0);

        for (idx, (me, opp, opp_view, my_step)) in
            [(&a, &b, &opp_for_a, step_a), (&b, &a, &opp_for_b, step_b)].into_iter().enumerate()
        {
            let row_id = if idx == 0 { game_id.clone() } else { format!("{game_id}:{}", user_key(&me.user)) };
            let row = GameRow {
                id: row_id,
                table_id: table_id.clone(),
                user: user_key(&me.user),
                format: format.clone(),
                queue: queue.clone(),
                season,
                bot: format!("human:{}", user_key(&opp.user)),
                deck: me.deck_name.clone(),
                status: "playing".into(),
                started: now,
                ended: None,
                step_before: Some(my_step),
                step_after: None,
                rating_before: Some(me.rating),
                rating_after: None,
                engine: Some("rust".into()),
                bot_deck: Some(opp.deck.to_string()),
                bot_deck_variant: None,
                bot_archetype: Some("midrange".into()),
                turns: None,
                game_score: None,
                pod_bots: None,
                opponent_kind: "human".into(),
                opponent_name: Some(opp.user.clone()),
                ghost_owner: None,
                placement: None,
                pilot_json: Some(opp_view.to_string()),
            };
            self.store.start_game(&row).await;
        }

        let mut human_decks = HashMap::new();
        human_decks.insert(user_key(&a.user), (a.deck_name.clone(), a.deck.clone()));
        human_decks.insert(user_key(&b.user), (b.deck_name.clone(), b.deck.clone()));
        self.live_matches.lock().unwrap().insert(
            table_id.clone(),
            LiveMatchContext { pod: false, human_decks, bot_ratings: Vec::new(), pod_picks: Vec::new() },
        );

        Ok(json!({
            "tableId": table_id,
            "gameId": game_id,
            "opponent": opp_for_b,
            "podOpponents": Value::Null,
            "opponentKind": "human",
            "warm": [],
        }))
    }

    // -------------------------------------------------------------------------
    // Outcome Recording & Post-Match Resolution
    // -------------------------------------------------------------------------

    /// Direct helper (also used by tests) to apply one 1v1 outcome for a human against an opponent rating.
    pub async fn record_ranked_outcome(&self, user: &str, queue: &str, format: &str, won: bool, opp_rating: f64) {
        let now = now_ms();
        let season = self.current_season(now).await;
        self.rollover(user, format, queue, season, now).await;

        let ukey = user_key(user);
        let subj = user_subject(&ukey);
        let prev_r = self.player_rating(&ukey, format, queue, now).await;
        let prev_games = self.store.rating(&subj, format, queue).await.map(|r| r.games).unwrap_or(0);
        let score = if won { 1.0 } else { 0.0 };
        let new_r = update_rating(
            prev_r,
            &[GameOutcome { opponent: Rating::new(opp_rating, 100.0, ratings::START_VOLATILITY), score }],
            PLAYER_MIN_RD,
        );
        self.store.put_rating(&subj, format, queue, new_r, prev_games + 1, now).await;

        let mut standing = self
            .store
            .standing(&ukey, format, queue, season)
            .await
            .unwrap_or_else(|| StandingRow::empty(&ukey, format, queue, season, now));
        let mv = after(standing.step, standing.streak, score);
        standing.step = mv.step;
        standing.peak = standing.peak.max(mv.step);
        standing.streak = mv.streak;
        if won {
            standing.won += 1;
        } else {
            standing.lost += 1;
        }
        standing.updated = now;
        self.store.put_standing(&standing).await;
    }

    /// Completes a finished ladder/league match, updating human ratings/ranks (without mutating
    /// calibrated bot ratings!), logging bot telemetry, paying climb + contract rewards, capturing
    /// opt-in community ghosts, crediting ghost defense rewards, and returning rich summaries
    /// for `CareerResultsScreen`.
    #[allow(clippy::too_many_arguments)]
    pub async fn finish_match_detailed(
        &self,
        table_id: &str,
        game_id: &str,
        match_winner: Option<&str>,
        options: &Value,
        seats: &[(String, bool)],
        seat_wins: &[(String, usize)],
        turns: u32,
        summary: Option<&Value>,
    ) -> Vec<RankedMatchSummary> {
        let now = now_ms();
        self.sideboarder.forget(table_id);
        let ctx = self.live_matches.lock().unwrap().remove(table_id);
        let playing_rows = self.store.playing_games_for_table(table_id, game_id).await;

        if playing_rows.is_empty() {
            // Fallback for rated tables created directly via lobby options (not ladderPlay)
            let is_ranked = options.get("rated").and_then(Value::as_bool) == Some(true)
                || options.get("ladder").and_then(Value::as_bool) == Some(true)
                || options.get("queue").and_then(Value::as_str).is_some_and(|s| !s.is_empty());
            if !is_ranked {
                return Vec::new();
            }
            let queue = options.get("queue").and_then(Value::as_str).unwrap_or("open").to_lowercase();
            let format = options.get("format").and_then(Value::as_str).unwrap_or("standard").to_lowercase();
            if let Some(winner) = match_winner.filter(|w| !w.is_empty()) {
                for (name, human) in seats {
                    if *human {
                        self.record_ranked_outcome(name, &queue, &format, name.eq_ignore_ascii_case(winner), 1200.0)
                            .await;
                    }
                }
            }
            return Vec::new();
        }

        let is_pvp = playing_rows.len() == 2 && playing_rows.iter().all(|r| r.opponent_kind == "human");
        let mut pre_ratings: HashMap<String, (Rating, i64)> = HashMap::new();
        for row in &playing_rows {
            let subj = user_subject(&row.user);
            let r = self.player_rating(&row.user, &row.format, &row.queue, now).await;
            let games = self.store.rating(&subj, &row.format, &row.queue).await.map(|x| x.games).unwrap_or(0);
            pre_ratings.insert(row.user.clone(), (r, games));
        }

        let mut summaries = Vec::new();
        let cpool = self.career_pool.read().unwrap().clone();
        let solo_db = self.solo_db_path.read().unwrap().clone();

        for row in &playing_rows {
            let ukey = row.user.clone();
            let display_user = seats
                .iter()
                .find(|(n, h)| *h && n.eq_ignore_ascii_case(&ukey))
                .map(|(n, _)| n.clone())
                .unwrap_or_else(|| ukey.clone());
            self.rollover(&ukey, &row.format, &row.queue, row.season, now).await;

            let existing_standing = self.store.standing(&ukey, &row.format, &row.queue, row.season).await;
            let first_game = existing_standing.is_none();
            let mut standing = existing_standing
                .unwrap_or_else(|| StandingRow::empty(&ukey, &row.format, &row.queue, row.season, now));
            let peak_before = standing.peak;

            let is_pod = ctx.as_ref().is_some_and(|c| c.pod)
                || row.queue == "pod"
                || row.pod_bots.as_deref().is_some_and(|s| !s.is_empty());
            let (player_before, prev_games) =
                pre_ratings.get(&ukey).copied().unwrap_or_else(|| (Rating::start_for_queue(&row.queue), 0));

            let (status, score, placement_opt, player_after, mv) = if is_pod {
                let placement_val = compute_pod_placement(&display_user, match_winner, summary, seats);
                let sc = match placement_val {
                    1 => 1.0,
                    2 => 0.5,
                    _ => 0.0,
                };
                let pod_opp_ratings: Vec<Rating> = if let Some(c) = ctx.as_ref().filter(|c| !c.bot_ratings.is_empty()) {
                    c.bot_ratings.clone()
                } else {
                    vec![Rating::new(1250.0, 60.0, ratings::START_VOLATILITY); 3]
                };
                let new_r = update_pod_rating(player_before, &pod_opp_ratings, placement_val, PLAYER_MIN_RD);
                let m = after_pod(standing.step, standing.streak, placement_val);
                let st = if placement_val == 1 { "won" } else { "lost" };
                (st, sc, Some(placement_val), new_r, m)
            } else {
                let (st, sc) = match match_winner.filter(|w| !w.is_empty()) {
                    Some(w) if w.eq_ignore_ascii_case(&ukey) => ("won", 1.0),
                    Some(_) => ("lost", 0.0),
                    None => ("drew", 0.5),
                };
                let opp_r = if is_pvp {
                    let other_key = row.bot.strip_prefix("human:").unwrap_or(&row.bot).to_lowercase();
                    pre_ratings.get(&other_key).map(|(r, _)| *r).unwrap_or_else(|| Rating::start_for_queue(&row.queue))
                } else if let Some(c) = ctx.as_ref().and_then(|c| c.bot_ratings.first().copied()) {
                    c
                } else if let Some(b) = self.roster.read().unwrap().bot(&row.bot) {
                    b.start_rating()
                } else {
                    Rating::new(1250.0, 75.0, ratings::START_VOLATILITY)
                };
                let new_r = update_rating(player_before, &[GameOutcome { opponent: opp_r, score: sc }], PLAYER_MIN_RD);
                let m = after(standing.step, standing.streak, sc);
                (st, sc, None, new_r, m)
            };

            // Persist human rating ONLY (bot calibrated ratings remain frozen!)
            self.store
                .put_rating(&user_subject(&ukey), &row.format, &row.queue, player_after, prev_games + 1, now)
                .await;

            // Log bot telemetry (frozen bot rating integrity) or ghost defense
            if row.opponent_kind == "pilot" {
                let bot_won = status == "lost";
                let draw = status == "drew";
                self.store
                    .record_bot_telemetry(&row.bot, &row.format, &row.queue, bot_won, draw, player_before.rating, now)
                    .await;
                if is_pod {
                    if let Some(c) = ctx.as_ref() {
                        for p in c.pod_picks.iter().skip(1) {
                            self.store
                                .record_bot_telemetry(
                                    &p.bot_id,
                                    &row.format,
                                    &row.queue,
                                    bot_won,
                                    draw,
                                    player_before.rating,
                                    now,
                                )
                                .await;
                        }
                    }
                }
            } else if row.opponent_kind == "ghost" {
                let ghost_won = status == "lost";
                let _ = ghosts::record_ghost_defense(
                    &self.store,
                    &self.solo,
                    solo_db.as_deref(),
                    cpool.as_ref(),
                    &row.bot,
                    &display_user,
                    ghost_won,
                    now,
                )
                .await;
            }

            // Compute newly reached ranks
            let from_rank: i64 = if first_game { -1 } else { rank_index(standing.peak) as i64 };
            let to_rank: i64 = rank_index(standing.peak.max(mv.step)) as i64;
            let mut reached = Vec::new();
            for r in (from_rank + 1)..=to_rank {
                if let Some(rname) = RANKS.get(r as usize) {
                    reached.push((*rname).to_string());
                }
            }

            let step_before = standing.step;
            standing.step = mv.step;
            standing.peak = standing.peak.max(mv.step);
            standing.streak = mv.streak;
            if score >= 1.0 {
                standing.won += 1;
            } else if score <= 0.0 {
                standing.lost += 1;
            } else {
                standing.drew += 1;
            }
            standing.updated = now;
            self.store.put_standing(&standing).await;

            let game_score = format_game_score(&display_user, seat_wins, options, placement_opt);
            self.store
                .end_game(
                    &row.id,
                    status,
                    now,
                    Some(step_before),
                    Some(mv.step),
                    Some(player_before.rating),
                    Some(player_after.rating),
                    Some(i64::from(turns)),
                    game_score.as_deref(),
                    placement_opt,
                )
                .await;

            // Pay climb rewards (lifetime cosmetics + recurring Season 2+ Open/Bo3/Pod or League climb)
            let mut paid = if row.queue == "league" {
                pay_league_climb(
                    &self.store,
                    cpool.as_ref(),
                    &ukey,
                    &row.format,
                    row.season,
                    first_game,
                    peak_before,
                    standing.peak,
                    &reached,
                    standing.won,
                    status == "won",
                    now,
                )
                .await
            } else {
                pay_ranked_climb(&self.store, cpool.as_ref(), &ukey, &row.format, &row.queue, row.season, &reached, now)
                    .await
            };

            // Evaluate & pay Seasonal Contracts
            let season_games = self.store.season_games(&ukey, &row.format, &row.queue, row.season).await;
            let contract_progress = {
                let roster = self.roster.read().unwrap();
                analytics::compute_season_analytics(&roster, &season_games).contract_progress
            };
            let contract_paid = pay_completed_contracts(
                &self.store,
                cpool.as_ref(),
                &ukey,
                &row.format,
                &row.queue,
                row.season,
                &contract_progress,
                now,
            )
            .await;
            paid.coins += contract_paid.coins;
            paid.xp += contract_paid.xp;
            paid.tokens += contract_paid.tokens;
            paid.contracts_completed = contract_paid.contracts_completed;

            // Opt-in Community Ghost capture on win
            if status == "won" {
                if let Some((dname, dval)) = ctx.as_ref().and_then(|c| c.human_decks.get(&ukey)) {
                    let _ = ghosts::maybe_capture_ghost(
                        &self.store,
                        &self.sessions,
                        &display_user,
                        &row.format,
                        dval,
                        dname,
                        player_after.rating,
                        now,
                    )
                    .await;
                }
            }

            let opp_view = {
                let roster = self.roster.read().unwrap();
                analytics::opponent_view_from_game_row(&roster, row)
            };
            let pod_opponents: Value = ctx
                .as_ref()
                .filter(|c| !c.pod_picks.is_empty())
                .map(|c| Value::Array(c.pod_picks.iter().map(MatchPick::opponent_view).collect()))
                .unwrap_or(Value::Null);

            let mut ladder_result = json!({
                "tableId": if row.table_id.is_empty() { table_id } else { &row.table_id },
                "format": row.format,
                "queue": row.queue,
                "status": status,
                "opponent": opp_view,
                "opponentKind": row.opponent_kind,
                "placement": placement_opt,
                "podOpponents": pod_opponents,
                "stepBefore": step_before,
                "stepAfter": mv.step,
                "labelBefore": label(step_before),
                "labelAfter": label(mv.step),
                "delta": mv.delta,
                "bonus": mv.bonus,
                "streak": mv.streak,
                "reached": reached,
                "cosmetics": paid.cosmetics,
                "tokens": paid.tokens,
                "packs": paid.packs,
                "coins": paid.coins,
                "wildcards": paid.wildcards,
                "contractsCompleted": paid.contracts_completed,
                "mythicRating": if mv.step >= MYTHIC_STEP { Some(player_after.rating.round() as i64) } else { None },
            });
            if let Some(owner) = &row.ghost_owner {
                ladder_result["ghostOwner"] = json!(owner);
            }

            let cache_key = format!("{}|{}", if row.table_id.is_empty() { table_id } else { &row.table_id }, ukey);
            {
                let mut cache = self.results_cache.lock().unwrap();
                if cache.len() > 500 {
                    cache.clear();
                }
                cache.insert(cache_key, ladder_result.clone());
            }

            let opp_name = opp_view["name"]
                .as_str()
                .filter(|s| !s.is_empty())
                .or(row.opponent_name.as_deref())
                .unwrap_or(&row.bot)
                .to_string();
            let opp_avatar = opp_view["avatar"].as_str().map(str::to_string);
            let opp_colors = opp_view["colors"].as_str().filter(|s| !s.is_empty()).map(str::to_string);
            let opp_title = opp_view["title"].as_str().filter(|s| !s.is_empty()).map(str::to_string);
            let opp_cover = opp_view
                .get("keyCards")
                .and_then(Value::as_array)
                .and_then(|arr| arr.first())
                .and_then(Value::as_str)
                .map(|card_name| json!({"name": card_name}));

            summaries.push(RankedMatchSummary {
                user: display_user,
                table_id: if row.table_id.is_empty() { table_id.to_string() } else { row.table_id.clone() },
                game_id: game_id.to_string(),
                format: row.format.clone(),
                queue: row.queue.clone(),
                won: status == "won",
                bo3: row.queue == "bo3" || options.get("winsNeeded").and_then(Value::as_u64).unwrap_or(1) > 1,
                pvp: is_pvp,
                opponent_id: row.bot.clone(),
                opponent_name: opp_name,
                opponent_avatar: opp_avatar,
                opponent_colors: opp_colors,
                opponent_title: opp_title,
                opponent_cover: opp_cover,
                opponent_kind: row.opponent_kind.clone(),
                ghost_owner: row.ghost_owner.clone(),
                ladder_result,
            });
        }

        summaries
    }

    /// Backward-compatible wrapper around `finish_match_detailed`.
    pub async fn finish_match(
        &self,
        table_id: &str,
        game_id: &str,
        match_winner: Option<&str>,
        options: &Value,
        seats: &[(String, bool)],
        turns: u32,
    ) -> bool {
        let summaries =
            self.finish_match_detailed(table_id, game_id, match_winner, options, seats, &[], turns, None).await;
        !summaries.is_empty()
            || options.get("rated").and_then(Value::as_bool) == Some(true)
            || options.get("ladder").and_then(Value::as_bool) == Some(true)
    }
}

fn compute_pod_placement(
    user: &str,
    match_winner: Option<&str>,
    summary: Option<&Value>,
    seats: &[(String, bool)],
) -> i64 {
    if match_winner.is_some_and(|w| w.eq_ignore_ascii_case(user)) {
        return 1;
    }
    // Check explicit placement or surviving/life order from host summary
    if let Some(players) = summary.and_then(|s| s.get("players")).and_then(Value::as_array) {
        let user_idx = seats.iter().position(|(n, _)| n.eq_ignore_ascii_case(user));
        if let Some(uidx) = user_idx {
            let my_life = players.get(uidx).and_then(|p| p.get("life")).and_then(Value::as_i64).unwrap_or(0);
            let better = players
                .iter()
                .enumerate()
                .filter(|(i, p)| *i != uidx && p.get("life").and_then(Value::as_i64).unwrap_or(0) > my_life)
                .count();
            return ((better as i64) + 1).clamp(2, 4);
        }
    }
    3
}

fn format_game_score(
    user: &str,
    seat_wins: &[(String, usize)],
    options: &Value,
    placement: Option<i64>,
) -> Option<String> {
    if let Some(p) = placement {
        return Some(format!("#{p}"));
    }
    if options.get("winsNeeded").and_then(Value::as_u64).unwrap_or(1) > 1 && seat_wins.len() == 2 {
        let mine = seat_wins.iter().find(|(n, _)| n.eq_ignore_ascii_case(user)).map(|(_, w)| *w).unwrap_or(0);
        let theirs = seat_wins.iter().find(|(n, _)| !n.eq_ignore_ascii_case(user)).map(|(_, w)| *w).unwrap_or(0);
        return Some(format!("{mine}-{theirs}"));
    }
    None
}

fn hash_str(s: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

fn deck_display_name(deck: &Value) -> String {
    deck.get("name").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).unwrap_or("Deck").to_string()
}

fn default_league_starters(format: &str) -> Value {
    let cards = if format == "commander" { 100 } else { 60 };
    json!([
        {"id": format!("{format}-aggro"), "name": "Ember Rush", "colors": "R", "cards": cards},
        {"id": format!("{format}-midrange"), "name": "Verdant Guard", "colors": "GW", "cards": cards},
        {"id": format!("{format}-control"), "name": "Tidebound Control", "colors": "UB", "cards": cards},
    ])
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
    use crate::career_modes::CareerModesManager;
    use crate::event::EventManager;
    use crate::game_api::GameManager;
    use crate::session::{PushEvent, ServerConfig};

    fn req(method: &str, params: Vec<Value>) -> Request {
        Request { id: Some(json!(1)), method: method.into(), params }
    }

    fn drain(rx: &mut tokio::sync::mpsc::UnboundedReceiver<PushEvent>) -> Vec<Value> {
        let mut out = Vec::new();
        while let Ok(ev) = rx.try_recv() {
            if let PushEvent::Event(v) = ev {
                out.push(v);
            }
        }
        out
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
        ladder.record_ranked_outcome("Alice", "open", "standard", true, 1250.0).await;
        let Outcome::Result(st) =
            ladder.call(&alice, &req("ladderState", vec![json!("standard"), json!("open")]), None).await
        else {
            panic!("expected ladder state");
        };
        assert_eq!(st["won"].as_i64(), Some(1));
        assert_eq!(st["step"].as_i64(), Some(1));
        assert!(st["contracts"].as_array().unwrap().len() >= 4);
        assert!(st["seasonEndPreview"]["coins"].as_i64().unwrap() > 0);
    }

    #[tokio::test]
    async fn ladder_and_league_play_create_real_tables_and_league_state_reads_career_profile() {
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

        sqlx::query(
            "INSERT INTO `profile` (`user`, `created`, `starter`, `coins`, `wc_common`, `wc_uncommon`, `wc_rare`, `wc_mythic`, `pack_tokens`) \
             VALUES ('alice', 1000, 'red', 175, 1, 2, 1, 1, 4)",
        )
        .execute(cm.pool())
        .await
        .unwrap();

        let Outcome::Result(ls) = ladder.call(&alice, &req("leagueState", vec![]), None).await else {
            panic!("expected leagueState");
        };
        assert_eq!(ls["coins"], 175);
        assert_eq!(ls["packTokens"], 4);
        assert_eq!(ls["wildcards"], json!({"common": 1, "uncommon": 2, "rare": 1, "mythic": 1}));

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
        assert_eq!(crafted["coins"], 150);
        assert_eq!(crafted["wildcards"], json!({"common": 0, "uncommon": 1, "rare": 0, "mythic": 1}));

        // ladderPlay creates a real LobbyManager table + emits LADDER_MATCH_FOUND, HOST_GAME, START_GAME
        let Outcome::Result(lp) = ladder.call(&alice, &req("ladderPlay", vec![json!("standard")]), None).await else {
            panic!("expected ladderPlay");
        };
        let l_tid = lp["tableId"].as_str().unwrap().to_string();
        let l_gid = lp["gameId"].as_str().unwrap().to_string();
        let l_table = lobby.table_for_game(&l_gid).expect("ladderPlay should create real lobby table");
        assert_eq!(l_table.table_id, l_tid);
        let evts = drain(&mut rx);
        let l_host = evts.iter().find(|e| e["method"] == "HOST_GAME").expect("HOST_GAME");
        assert_eq!(l_host["objectId"], l_gid);
        assert!(!l_host["data"]["seats"][1]["deck"].as_array().unwrap().is_empty());
        assert_eq!(l_host["data"]["botPacing"], "natural");
        assert_eq!(l_host["data"]["smartConcede"], true);
        assert_eq!(l_host["data"]["botEmotes"], true);
        assert!(l_host["data"]["seats"][1]["userData"]["level"].as_u64().unwrap() >= 3);
        assert!(evts.iter().any(|e| e["method"] == "LADDER_MATCH_FOUND"));
        assert!(evts.iter().any(|e| e["method"] == "START_GAME" && e["data"]["currentTableId"] == l_tid));

        // While playing, ladderGameDeck hides deck (anti-cheat); once finished, exposes exact 75 played
        let Outcome::Result(while_playing) =
            ladder.call(&alice, &req("ladderGameDeck", vec![json!(l_gid)]), None).await
        else {
            panic!("expected null while playing");
        };
        assert!(while_playing.is_null());

        let summaries = ladder
            .finish_match_detailed(
                &l_tid,
                &l_gid,
                Some("Alice"),
                &l_table.options,
                &[("Alice".into(), true)],
                &[],
                6,
                None,
            )
            .await;
        assert_eq!(summaries.len(), 1);
        assert!(summaries[0].won);
        assert_eq!(summaries[0].opponent_kind, "pilot");

        let Outcome::Result(gdeck) = ladder.call(&alice, &req("ladderGameDeck", vec![json!(l_gid)]), None).await else {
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
        let lg_evts = drain(&mut rx);
        let lg_host = lg_evts.iter().find(|e| e["method"] == "HOST_GAME").expect("league HOST_GAME");
        assert_eq!(lg_host["data"]["career"]["kind"], "league");
        assert!(lg_evts.iter().any(|e| e["method"] == "START_GAME"));
    }

    #[test]
    fn seasons_2_month_calendar_and_pod_glicko_baseline() {
        let s = Seasons::from_settings(Some("2026-11-01"), Some("2"));
        let nov_1 = s.starts_at(0);
        let jan_1 = s.starts_at(1);
        let mar_1 = s.starts_at(2);
        assert_eq!(s.index(nov_1), 0);
        assert_eq!(s.index(jan_1 - 1), 0);
        assert_eq!(s.index(jan_1), 1);
        assert_eq!(s.index(mar_1), 2);
        assert_eq!(Seasons::name(0), "Season 1");
        assert_eq!(Seasons::name(1), "Season 2");

        // Pod Glicko-2 neutral baseline at equal rating must equal 0.375 with zero net drift
        let player = Rating::new(1400.0, 80.0, 0.06);
        let pod = [Rating::new(1400.0, 50.0, 0.06), Rating::new(1400.0, 50.0, 0.06), Rating::new(1400.0, 50.0, 0.06)];
        let exp = ratings::expected_pod(player, pod[0]);
        assert!((exp - 0.375).abs() < 1e-6, "expected pod baseline 0.375, got {exp}");

        let d1 = update_pod_rating(player, &pod, 1, PLAYER_MIN_RD).rating - player.rating;
        let d2 = update_pod_rating(player, &pod, 2, PLAYER_MIN_RD).rating - player.rating;
        let d3 = update_pod_rating(player, &pod, 3, PLAYER_MIN_RD).rating - player.rating;
        let d4 = update_pod_rating(player, &pod, 4, PLAYER_MIN_RD).rating - player.rating;
        assert!(d1 > 0.0);
        assert!(d2 > 0.0 && d2 < d1);
        assert!(d3 < 0.0);
        assert!((d3 - d4).abs() < 1e-9);
        // Zero drift across uniform 1st..4th finishes at equal skill
        assert!((d1 + d2 + d3 + d4).abs() < 1.5, "pod drift too high: {}", d1 + d2 + d3 + d4);
    }

    #[test]
    fn six_rank_difficulty_curve_floors_gating_ghosts_and_skill8_boss_cosmetics() {
        use matchmaker::{is_bracket_eligible, is_ghost_eligible};
        use roster::{BotEntry, Persona};
        use seasons::{effective_target, frame_for_bot, level_for_bot, rank_profile};
        use store::GhostRow;

        // 1. Target offsets, Elo floors, and loss-streak caps across all 6 ranks
        assert_eq!(rank_profile(0).target_offset, -40.0);
        assert_eq!(rank_profile(0).elo_floor, None);
        assert_eq!(effective_target(1100.0, 0, 0), 1060.0);
        assert_eq!(effective_target(1100.0, 0, 3), 985.0);

        assert_eq!(rank_profile(1).target_offset, -25.0);
        assert_eq!(rank_profile(1).elo_floor, None);
        assert_eq!(effective_target(1200.0, 1, 0), 1175.0);

        assert_eq!(rank_profile(2).target_offset, -15.0);
        assert_eq!(rank_profile(2).elo_floor, Some(1200.0));
        assert_eq!(effective_target(1260.0, 2, 0), 1245.0);
        assert_eq!(effective_target(1180.0, 2, 3), 1200.0);

        assert_eq!(rank_profile(3).target_offset, 0.0);
        assert_eq!(rank_profile(3).elo_floor, Some(1350.0));
        assert_eq!(effective_target(1400.0, 3, 0), 1400.0);
        assert_eq!(effective_target(1300.0, 3, 0), 1350.0);

        assert_eq!(rank_profile(4).target_offset, 25.0);
        assert_eq!(rank_profile(4).elo_floor, Some(1480.0));
        assert_eq!(effective_target(1520.0, 4, 0), 1545.0);
        // Diamond loss-streak relief capped at -25 (even at 5 losses) and never below 1480
        assert_eq!(effective_target(1520.0, 4, 5), 1520.0);
        assert_eq!(effective_target(1460.0, 4, 5), 1480.0);

        assert_eq!(rank_profile(5).target_offset, 40.0);
        assert_eq!(rank_profile(5).elo_floor, Some(1560.0));
        assert_eq!(effective_target(1600.0, 5, 0), 1640.0);
        // Mythic has zero loss-streak handicap
        assert_eq!(effective_target(1600.0, 5, 5), 1640.0);
        assert_eq!(effective_target(1500.0, 5, 5), 1560.0);

        // 2. Pip rules: Bronze no loss + streaks through Gold, Platinum/Diamond +1/-1 with rank floor
        assert_eq!(seasons::after(5, 0, 0.0).step, 5); // Bronze no pip loss
        assert_eq!(seasons::after(5, 2, 1.0).delta, 2); // Bronze 3-streak +2
        assert_eq!(seasons::after(20, 0, 0.0).step, 20); // Silver tier floor
        assert_eq!(seasons::after(35, 2, 1.0).delta, 2); // Gold 3-streak +2
        assert_eq!(seasons::after(50, 2, 1.0).delta, 1); // Platinum no streak bonus
        assert_eq!(seasons::after(48, 0, 0.0).step, 48); // Platinum 4 rank floor
        assert_eq!(seasons::after(68, 2, 1.0).delta, 1); // Diamond no streak bonus
        assert_eq!(seasons::after(64, 0, 0.0).step, 64); // Diamond 4 rank floor

        // 3. Skill and tier bracket gating across all 6 ranks
        let make_bot = |tier: &str, skill: i64| BotEntry {
            id: format!("b-{tier}-s{skill}"),
            format: "standard".into(),
            deck: format!("standard/{tier}.dck"),
            tier: tier.into(),
            skill,
            ..BotEntry::default()
        };
        assert!(is_bracket_eligible(&make_bot("brew", 3), 0));
        assert!(!is_bracket_eligible(&make_bot("brew", 5), 0));
        assert!(!is_bracket_eligible(&make_bot("meta", 3), 0));
        assert!(is_bracket_eligible(&make_bot("tier2", 5), 1));
        assert!(!is_bracket_eligible(&make_bot("meta", 7), 1));
        assert!(!is_bracket_eligible(&make_bot("meta", 8), 1));
        assert!(is_bracket_eligible(&make_bot("meta", 7), 2));
        assert!(!is_bracket_eligible(&make_bot("meta", 8), 2));
        assert!(is_bracket_eligible(&make_bot("meta", 7), 3));
        assert!(!is_bracket_eligible(&make_bot("brew", 5), 3));
        assert!(!is_bracket_eligible(&make_bot("meta", 8), 3));
        assert!(is_bracket_eligible(&make_bot("meta", 7), 4));
        assert!(is_bracket_eligible(&make_bot("meta", 8), 4));
        assert!(!is_bracket_eligible(&make_bot("meta", 5), 4));
        assert!(!is_bracket_eligible(&make_bot("rogue", 7), 4));
        assert!(is_bracket_eligible(&make_bot("meta", 8), 5));
        assert!(is_bracket_eligible(&make_bot("tier2", 7), 5));
        assert!(!is_bracket_eligible(&make_bot("budget", 7), 5));

        // 4. Community Ghost rank floor & upper protection filtering
        let empty = HashSet::new();
        let low_ghost = GhostRow {
            id: "ghost-low".into(),
            owner: "Newbie".into(),
            format: "standard".into(),
            deck_name: "Budget Aggro".into(),
            deck_json: json!({"cards": [], "sideboard": [{"cardName": "Abrade", "amount": 4}]}).to_string(),
            colors: "R".into(),
            archetype: "aggro".into(),
            rating: 1220.0,
            avatar: None,
            sleeve: None,
            playmat: None,
            frame: None,
            title: None,
            wins: 0,
            losses: 0,
            created_at: 0,
            updated_at: 0,
        };
        let mythic_ghost = GhostRow { id: "ghost-mythic".into(), rating: 1640.0, ..low_ghost.clone() };
        // Low ghost blocked in Diamond (floor 1480) and Mythic (floor 1560)
        assert!(!is_ghost_eligible(&low_ghost, 4, 1520.0, "open", None, &empty));
        assert!(!is_ghost_eligible(&low_ghost, 5, 1600.0, "open", None, &empty));
        // High ghost allowed in Mythic, blocked in Bronze/Silver
        assert!(is_ghost_eligible(&mythic_ghost, 5, 1620.0, "open", None, &empty));
        assert!(!is_ghost_eligible(&mythic_ghost, 0, 1180.0, "open", None, &empty));
        assert!(!is_ghost_eligible(&mythic_ghost, 1, 1250.0, "open", None, &empty));

        // Even across 100 seeds, pick_opponent in Mythic must NEVER return the 1220 ghost
        let roster = LadderRoster::load(None);
        for seed in 1..=100u64 {
            let pick = matchmaker::pick_opponent(
                &roster,
                "standard",
                "open",
                1600.0,
                80,
                &[],
                std::slice::from_ref(&low_ghost),
                seed,
            )
            .unwrap();
            assert_ne!(pick.opponent_kind, "ghost", "Mythic must never draw below-floor ghost");
        }

        // 5. Skill 8 Mythic Boss cosmetic flair (frame-mythic, level 85..=100, archmage fallback title)
        let boss_persona = Persona { name: "Kaelen".into(), ..Persona::default() };
        let ud = LadderRoster::bot_user_data_with_skill(&boss_persona, "UB", 1680.0, 8);
        assert_eq!(ud["frame"], "frame-mythic");
        assert_eq!(ud["title"], "archmage");
        let lvl = ud["level"].as_u64().unwrap();
        assert!((85..=100).contains(&lvl), "expected Mythic Boss level 85..=100, got {lvl}");
        assert_eq!(frame_for_bot(1680.0, 8), "frame-mythic");
        assert!((85..=100).contains(&level_for_bot(1500.0, 8)));
        assert_eq!(level_for_bot(1800.0, 8), 100);
    }

    #[test]
    fn diversity_monte_carlo_and_bronze_bracket_protection() {
        let roster = LadderRoster::load(None);
        for fmt in ["standard", "modern", "pioneer", "pauper", "commander"] {
            let bots = roster.bots_for(fmt, "open");
            let unique_decks: HashSet<&str> = bots.iter().map(|b| b.deck_key()).collect();
            if unique_decks.len() < 14 {
                // Skip strict eff_N >= 10 assertion only if running without repo assets
                return;
            }

            // 1. Bronze, Gold, Diamond, and Mythic Monte Carlo: 200 games each -> eff_N >= 10.0,
            //    zero back-to-back family repeats, and strict rank skill/tier protection.
            for (band_name, target_rating, step) in [
                ("bronze", 1120.0, 4_i64),
                ("gold", 1320.0, 36_i64),
                ("diamond", 1520.0, 68_i64),
                ("mythic", 1620.0, 80_i64),
            ] {
                let mut counts: HashMap<String, usize> = HashMap::new();
                let mut recent_band: Vec<GameRow> = Vec::new();
                let mut prev_family: Option<String> = None;
                let mut s8_picks = 0usize;
                let mut rng2 = matchmaker::MatchRng::new(1337 + step as u64);
                for g in 0..200 {
                    let picked =
                        matchmaker::pick_bot(&roster, fmt, "open", target_rating, step, &recent_band, &mut rng2)
                            .unwrap();
                    if picked.skill >= 8 {
                        s8_picks += 1;
                    }
                    if band_name == "bronze" {
                        assert_ne!(
                            picked.effective_tier(),
                            "meta",
                            "{fmt} Bronze player must never face meta deck: {}",
                            picked.id
                        );
                        assert!(
                            picked.skill <= 3,
                            "{fmt} Bronze player must never face skill > 3 bot: {} (skill={})",
                            picked.id,
                            picked.skill
                        );
                    } else if band_name == "diamond" || band_name == "mythic" {
                        assert!(
                            (7..=8).contains(&picked.skill),
                            "{fmt}/{band_name} must face skill 7..=8 bot: {} (skill={})",
                            picked.id,
                            picked.skill
                        );
                        assert!(
                            matches!(picked.effective_tier().as_str(), "meta" | "tier2"),
                            "{fmt}/{band_name} must face meta or tier2 deck: {} (tier={})",
                            picked.id,
                            picked.effective_tier()
                        );
                    }
                    let fam = picked.effective_family();
                    if let Some(pf) = &prev_family {
                        assert_ne!(pf, &fam, "{fmt}/{band_name} back-to-back family repeat at game {g}: {fam}");
                    }
                    prev_family = Some(fam);
                    *counts.entry(picked.deck_key().to_string()).or_default() += 1;
                    recent_band.insert(
                        0,
                        GameRow {
                            id: format!("gg-{fmt}-{band_name}-{g}"),
                            table_id: format!("gt-{fmt}-{band_name}-{g}"),
                            user: "tester".into(),
                            format: fmt.into(),
                            queue: "open".into(),
                            season: 0,
                            bot: picked.id.clone(),
                            deck: "My Deck".into(),
                            status: if g % 2 == 0 { "won" } else { "lost" }.into(),
                            started: g as i64 * 1000,
                            ended: Some(g as i64 * 1000 + 500),
                            step_before: Some(step),
                            step_after: Some(step),
                            rating_before: Some(target_rating),
                            rating_after: Some(target_rating),
                            engine: Some("rust".into()),
                            bot_deck: None,
                            bot_deck_variant: Some(picked.deck_key().to_string()),
                            bot_archetype: Some(picked.effective_archetype()),
                            turns: Some(7),
                            game_score: None,
                            pod_bots: None,
                            opponent_kind: "pilot".into(),
                            opponent_name: None,
                            ghost_owner: None,
                            placement: None,
                            pilot_json: None,
                        },
                    );
                    recent_band.truncate(20);
                }
                let n = 200.0;
                let entropy: f64 = counts
                    .values()
                    .map(|&c| {
                        let p = (c as f64) / n;
                        -p * p.ln()
                    })
                    .sum();
                let eff_n = entropy.exp();
                assert!(
                    eff_n >= 10.0,
                    "{fmt}/{band_name}: expected effective deck diversity eff_N >= 10.0, got {eff_n:.2} (unique={})",
                    counts.len()
                );
                if band_name == "mythic" {
                    let s8_available: HashSet<&str> =
                        bots.iter().filter(|b| b.skill >= 8).map(|b| b.deck_key()).collect();
                    if s8_available.len() >= matchmaker::MIN_DISTINCT_DECKS {
                        assert!(
                            s8_picks >= 140,
                            "{fmt}/mythic: expected >= 70% skill-8 Mythic Boss picks when {} s8 decks exist, got {s8_picks}/200",
                            s8_available.len()
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn bo3_sideboard_resets_to_game1_base_and_uses_fallback() {
        let base_deck = json!({
            "name": "Generic Bo3 Deck",
            "cards": [
                {"cardName": "Swamp", "amount": 24},
                {"cardName": "Doom Blade", "amount": 4},
                {"cardName": "Fatal Push", "amount": 4},
                {"cardName": "Vampire Nighthawk", "amount": 4},
                {"cardName": "Walking Corpse", "amount": 24},
            ],
            "sideboard": [
                {"cardName": "Duress", "amount": 4},
                {"cardName": "Leyline of the Void", "amount": 4},
                {"cardName": "Weather the Storm", "amount": 4},
                {"cardName": "Abrade", "amount": 3},
            ],
        });
        let playbooks = roster::PlaybooksBundle::default();

        // Game 2 against Graveyard brings in Leyline of the Void
        let gy_seen: HashSet<String> =
            ["Stitcher's Supplier", "Arclight Phoenix", "Faithless Looting"].iter().map(|s| (*s).to_string()).collect();
        let (g2, tag2, swapped2) = apply_sideboard(&base_deck, None, &gy_seen, &playbooks);
        assert_eq!(tag2, "vs_graveyard");
        assert!(swapped2 > 0);
        assert_eq!(roster::count_card_in_array(g2["cards"].as_array().unwrap(), "Leyline of the Void"), 4);
        // Exact 60 + 15 preserved
        let main_sum: u64 = g2["cards"].as_array().unwrap().iter().map(|c| c["amount"].as_u64().unwrap()).sum();
        let sb_sum: u64 = g2["sideboard"].as_array().unwrap().iter().map(|c| c["amount"].as_u64().unwrap()).sum();
        assert_eq!(main_sum, 60);
        assert_eq!(sb_sum, 15);

        // Game 3 starting from immutable base_deck against Control brings in Duress (and NOT Leyline from Game 2)
        let ctrl_seen: HashSet<String> =
            ["Counterspell", "Supreme Verdict", "Teferi, Hero of Dominaria"].iter().map(|s| (*s).to_string()).collect();
        let (g3, tag3, swapped3) = apply_sideboard(&base_deck, None, &ctrl_seen, &playbooks);
        assert_eq!(tag3, "vs_control");
        assert!(swapped3 > 0);
        assert_eq!(roster::count_card_in_array(g3["cards"].as_array().unwrap(), "Duress"), 4);
        assert_eq!(roster::count_card_in_array(g3["cards"].as_array().unwrap(), "Leyline of the Void"), 0);
    }

    #[tokio::test]
    async fn human_first_queue_pairs_widens_backfills_and_cancels() {
        let sessions = SessionManager::in_memory(ServerConfig::default()).await.unwrap();
        let lobby = LobbyManager::in_memory(sessions.clone(), EventManager::new()).await.unwrap();
        let games = GameManager::new(std::env::temp_dir(), sessions.clone(), lobby.clone());
        let solo = SoloManager::in_memory(sessions.clone(), lobby.clone(), games).await.unwrap();
        let ladder = LadderManager::in_memory(sessions.clone(), lobby.clone(), solo).await.unwrap();
        ladder.set_queue_wait_secs(10);

        let (tx_a, mut rx_a) = tokio::sync::mpsc::unbounded_channel();
        let (tx_b, mut rx_b) = tokio::sync::mpsc::unbounded_channel();
        sessions.register_connection(1, "127.0.0.1", tx_a);
        sessions.register_connection(2, "127.0.0.2", tx_b);
        let alice = Caller { user: Some("Alice".into()), ip: "127.0.0.1".into(), connection: 1, ..Caller::default() };
        let bob = Caller { user: Some("Bob".into()), ip: "127.0.0.2".into(), connection: 2, ..Caller::default() };
        sessions.call(&alice, &req("connectUser", vec![json!("Alice"), json!(""), json!("s1")])).await;
        sessions.call(&bob, &req("connectUser", vec![json!("Bob"), json!(""), json!("s2")])).await;

        // 1. Prefs default + update
        let Outcome::Result(p0) = ladder.call(&alice, &req("ladderPrefsGet", vec![]), None).await else {
            panic!("prefs");
        };
        assert_eq!(p0["preferHumans"], true);
        assert_eq!(p0["shareRankedGhosts"], false);

        // 2. Alice joins Human-First queue -> queued
        let deck = fallback_deck_for_format("standard", "Alice Red");
        let Outcome::Result(q1) = ladder
            .call(&alice, &req("ladderQueueJoin", vec![json!("standard"), deck.clone(), json!("open")]), None)
            .await
        else {
            panic!("expected queue result");
        };
        assert_eq!(q1["queued"], true);
        assert!(drain(&mut rx_a)
            .iter()
            .any(|e| e["method"] == "LADDER_QUEUE_STATUS" && e["data"]["state"] == "searching"));

        // 3. Cancel works cleanly
        assert_eq!(ladder.call(&alice, &req("ladderQueueCancel", vec![]), None).await, Outcome::Result(json!(true)));
        assert!(drain(&mut rx_a)
            .iter()
            .any(|e| e["method"] == "LADDER_QUEUE_STATUS" && e["data"]["state"] == "cancelled"));

        // 4. Alice + Bob within +-250 Elo pair into real PvP Ranked match
        let _ = ladder
            .call(&alice, &req("ladderQueueJoin", vec![json!("standard"), deck.clone(), json!("open")]), None)
            .await;
        let _ = drain(&mut rx_a);
        let Outcome::Result(q2) = ladder
            .call(&bob, &req("ladderQueueJoin", vec![json!("standard"), deck.clone(), json!("open")]), None)
            .await
        else {
            panic!("expected immediate PvP pair");
        };
        assert_eq!(q2["queued"], false);
        assert_eq!(q2["match"]["opponentKind"], "human");
        let a_evts = drain(&mut rx_a);
        let b_evts = drain(&mut rx_b);
        assert!(a_evts.iter().any(|e| e["method"] == "LADDER_MATCH_FOUND" && e["data"]["opponentKind"] == "human"));
        assert!(b_evts.iter().any(|e| e["method"] == "LADDER_MATCH_FOUND" && e["data"]["opponentKind"] == "human"));
        let tid = q2["match"]["tableId"].as_str().unwrap().to_string();
        let gid = q2["match"]["gameId"].as_str().unwrap().to_string();
        let tbl = lobby.table_for_game(&gid).expect("PvP table active");

        // Finish PvP match: both humans get updated standings & ratings
        let summaries = ladder
            .finish_match_detailed(
                &tid,
                &gid,
                Some("Alice"),
                &tbl.options,
                &[("Alice".into(), true), ("Bob".into(), true)],
                &[],
                7,
                None,
            )
            .await;
        assert_eq!(summaries.len(), 2);
        assert!(summaries.iter().any(|s| s.user == "Alice" && s.won && s.pvp));
        assert!(summaries.iter().any(|s| s.user == "Bob" && !s.won && s.pvp));

        // 5. Timeout backfill seamlessly matches with bot/ghost
        let _ = ladder.call(&alice, &req("ladderQueueJoin", vec![json!("standard"), deck, json!("open")]), None).await;
        let _ = drain(&mut rx_a);
        ladder.sweep_queue_once(now_ms() + 15_000).await;
        let backfilled = drain(&mut rx_a);
        assert!(backfilled.iter().any(|e| e["method"] == "LADDER_MATCH_FOUND"));
        assert!(backfilled.iter().any(|e| e["method"] == "HOST_GAME"));
    }

    #[tokio::test]
    async fn ghost_capture_and_defense_credit_coins_and_inbox_notice() {
        let sessions = SessionManager::in_memory(ServerConfig::default()).await.unwrap();
        let lobby = LobbyManager::in_memory(sessions.clone(), EventManager::new()).await.unwrap();
        let games = GameManager::new(std::env::temp_dir(), sessions.clone(), lobby.clone());
        let solo = SoloManager::in_memory(sessions.clone(), lobby.clone(), games).await.unwrap();
        let cm = CareerModesManager::in_memory(sessions.clone()).await.unwrap();
        let ladder = LadderManager::in_memory(sessions.clone(), lobby.clone(), solo.clone())
            .await
            .unwrap()
            .with_career(cm.pool().clone());

        let alice = Caller { user: Some("Alice".into()), connection: 1, ..Caller::default() };
        // Opt-in to share ranked ghosts
        let _ = ladder.call(&alice, &req("ladderPrefsSet", vec![json!({"shareRankedGhosts": true})]), None).await;

        // Capture ghost on win with legal 60-card deck
        let legal_deck = fallback_deck_for_format("standard", "Alice Burn");
        let captured = ghosts::maybe_capture_ghost(
            ladder.store(),
            &sessions,
            "Alice",
            "standard",
            &legal_deck,
            "Alice Burn",
            1350.0,
            now_ms(),
        )
        .await;
        assert!(captured);

        // Alice never self-matches; Bob sees Alice's ghost
        assert!(ladder.store().ghosts_for_format("standard", "Alice").await.is_empty());
        let bob_ghosts = ladder.store().ghosts_for_format("standard", "Bob").await;
        assert_eq!(bob_ghosts.len(), 1);

        // Ghost defends against Bob -> Alice earns +15 coins and gets a solo notice
        let paid = ghosts::record_ghost_defense(
            ladder.store(),
            &solo,
            None,
            Some(cm.pool()),
            &bob_ghosts[0].id,
            "Bob",
            true,
            now_ms(),
        )
        .await;
        assert!(paid);
        let coins: i64 = sqlx::query_scalar("SELECT `coins` FROM `profile` WHERE `user` = 'alice'")
            .fetch_one(cm.pool())
            .await
            .unwrap();
        assert_eq!(coins, ghosts::GHOST_DEFENSE_COINS);
        assert!(solo.get_state("Alice", "ghost.lastDefense").await.is_some());
    }
}
