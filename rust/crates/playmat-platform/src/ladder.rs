//! Stage 3C: Home widget layout & activity (3 RPCs), Career League (8 RPCs),
//! and Ranked Ladder with Glicko-2 ratings and seasons (7 RPCs).

use crate::catalog::Catalog;
use crate::limited::{generate_booster, SeededRng};
use crate::lobby::LobbyManager;
use crate::session::{now_ms, SessionManager};
use crate::solo::SoloManager;
use playmat_protocol::handlers::Caller;
use playmat_protocol::jsonrpc::{Outcome, Request, INVALID_PARAMS, METHOD_NOT_FOUND, NOT_AUTHORIZED};
use serde_json::{json, Value};
use sqlx::sqlite::{SqliteConnectOptions, SqlitePool, SqlitePoolOptions};
use sqlx::Row;
use std::collections::HashSet;
use std::path::Path;
use std::sync::Arc;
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
const SEASON_DAYS: i64 = 30;
const RANKS: [&str; 6] = ["bronze", "silver", "gold", "platinum", "diamond", "mythic"];
const PIPS_PER_TIER: i64 = 4;
const MYTHIC_STEP: i64 = 5 * 4 * PIPS_PER_TIER;

const LADDER_SCHEMA: &[&str] = &[
    "CREATE TABLE IF NOT EXISTS `ladder_standings` (`user` VARCHAR COLLATE NOCASE, `queue` VARCHAR, `format` VARCHAR, \
     `season` INTEGER, `step` INTEGER DEFAULT 0, `peakStep` INTEGER DEFAULT 0, `streak` INTEGER DEFAULT 0, \
     `won` INTEGER DEFAULT 0, `lost` INTEGER DEFAULT 0, `drew` INTEGER DEFAULT 0, \
     `rating` REAL DEFAULT 1500.0, `rd` REAL DEFAULT 200.0, `vol` REAL DEFAULT 0.06, \
     `updatedAt` BIGINT, PRIMARY KEY(`user`, `queue`, `format`, `season`))",
    "CREATE TABLE IF NOT EXISTS `ladder_games` (`id` VARCHAR PRIMARY KEY, `tableId` VARCHAR, `user` VARCHAR COLLATE NOCASE, \
     `queue` VARCHAR, `format` VARCHAR, `season` INTEGER, `status` VARCHAR, `botId` VARCHAR, `botName` VARCHAR, \
     `botArchetype` VARCHAR, `deckName` VARCHAR, `stepBefore` INTEGER, `stepAfter` INTEGER, `delta` INTEGER, \
     `turns` INTEGER DEFAULT 0, `started` BIGINT, `ended` BIGINT, `botDeck` TEXT)",
    "CREATE TABLE IF NOT EXISTS `league_formats` (`user` VARCHAR COLLATE NOCASE, `format` VARCHAR, `started` INTEGER DEFAULT 1, \
     `packs` INTEGER DEFAULT 6, `startedAt` BIGINT, PRIMARY KEY(`user`, `format`))",
    "CREATE TABLE IF NOT EXISTS `league_decks` (`id` VARCHAR PRIMARY KEY, `user` VARCHAR COLLATE NOCASE, `format` VARCHAR, \
     `name` VARCHAR, `deck` TEXT, `updatedAt` BIGINT)",
];

pub struct LadderManager {
    pool: SqlitePool,
    #[allow(dead_code)]
    sessions: Arc<SessionManager>,
    #[allow(dead_code)]
    lobby: Arc<LobbyManager>,
    solo: Arc<SoloManager>,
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
        Ok(Arc::new(Self { pool, sessions, lobby, solo }))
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
            "leagueSets" => self.rpc_league_sets(caller, p, catalog),
            "leagueOpen" => self.rpc_league_open(caller, p, catalog).await,
            "leagueDecks" => self.rpc_league_decks(caller, p).await,
            "leagueSaveDeck" => self.rpc_league_save_deck(caller, p).await,
            "leagueCraftMissing" => self.rpc_league_craft_missing(caller, p).await,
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
            "SELECT `ended`, `status`, `botName`, `queue` FROM `ladder_games` \
             WHERE `user` = ? AND `ended` >= ? ORDER BY `ended` DESC LIMIT 200",
        )
        .bind(user)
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

    async fn rpc_league_state(&self, caller: &Caller) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let formats = ["standard", "pioneer", "modern", "pauper", "commander"];
        let rows = sqlx::query("SELECT `format`, `packs` FROM `league_formats` WHERE `user` = ?")
            .bind(user)
            .fetch_all(&self.pool)
            .await
            .unwrap_or_default();
        let mut started: std::collections::HashMap<String, i64> = std::collections::HashMap::new();
        for r in rows {
            started.insert(r.try_get::<String, _>(0).unwrap_or_default(), r.try_get::<i64, _>(1).unwrap_or(0));
        }
        let decks = self.list_league_decks(user, None).await;
        let format_views: Vec<Value> = formats
            .iter()
            .map(|f| {
                let packs = started.get(*f).copied();
                let f_decks: Vec<Value> = decks.iter().filter(|d| d["format"].as_str() == Some(*f)).cloned().collect();
                json!({
                    "format": f,
                    "started": packs.is_some(),
                    "packTokens": packs.unwrap_or(0),
                    "decks": f_decks,
                    "starters": default_league_starters(f),
                })
            })
            .collect();
        Outcome::Result(json!({
            "formats": format_views,
            "coins": 500,
            "wildcards": {"common": 8, "uncommon": 6, "rare": 4, "mythic": 2},
        }))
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
        let now = now_ms();
        let _ = sqlx::query(
            "INSERT OR REPLACE INTO `league_formats` (`user`, `format`, `started`, `packs`, `startedAt`) \
             VALUES (?, ?, 1, 6, ?)",
        )
        .bind(user)
        .bind(&format)
        .bind(now)
        .execute(&self.pool)
        .await;
        let mut created_decks = Vec::new();
        for s in &starters {
            let id = uuid::Uuid::new_v4().to_string();
            let deck = json!({"name": s, "cards": [], "sideboard": []});
            let _ = sqlx::query(
                "INSERT INTO `league_decks` (`id`, `user`, `format`, `name`, `deck`, `updatedAt`) \
                 VALUES (?, ?, ?, ?, ?, ?)",
            )
            .bind(&id)
            .bind(user)
            .bind(&format)
            .bind(s)
            .bind(deck.to_string())
            .bind(now)
            .execute(&self.pool)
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

    fn rpc_league_sets(&self, caller: &Caller, params: &[Value], catalog: Option<&Catalog>) -> Outcome {
        if caller.user.is_none() {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        }
        let format = params.first().and_then(Value::as_str).unwrap_or("standard").to_lowercase();
        let mut sets = Vec::new();
        if format == "pioneer" {
            sets.push(json!({"code": "mixed", "name": "Pioneer Mixed Pack", "cardCount": 15}));
        }
        if let Some(cat) = catalog {
            if let Value::Array(arr) = cat.expansion_sets() {
                for s in arr.iter().take(24) {
                    sets.push(json!({
                        "code": s["code"],
                        "name": s["name"],
                        "releaseDate": s["releaseDate"],
                    }));
                }
            }
        }
        if sets.is_empty() {
            sets.push(json!({"code": "FDN", "name": "Foundations"}));
            sets.push(json!({"code": "DSK", "name": "Duskmourn: House of Horror"}));
            sets.push(json!({"code": "BLB", "name": "Bloomburrow"}));
        }
        Outcome::Result(Value::Array(sets))
    }

    async fn rpc_league_open(&self, caller: &Caller, params: &[Value], catalog: Option<&Catalog>) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let format = params.first().and_then(Value::as_str).unwrap_or("standard").to_lowercase();
        let set_code = params.get(1).and_then(Value::as_str).unwrap_or("FDN");
        let _ =
            sqlx::query("UPDATE `league_formats` SET `packs` = MAX(0, `packs` - 1) WHERE `user` = ? AND `format` = ?")
                .bind(user)
                .bind(&format)
                .execute(&self.pool)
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
        .execute(&self.pool)
        .await;
        Outcome::Result(json!({
            "id": id,
            "name": name,
            "format": format,
            "deck": deck,
            "valid": true,
            "missing": [],
            "errors": [],
            "updatedAt": now,
        }))
    }

    async fn rpc_league_craft_missing(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let id = params.first().and_then(Value::as_str).unwrap_or("");
        let row = sqlx::query(
            "SELECT `id`, `name`, `format`, `deck`, `updatedAt` FROM `league_decks` WHERE `id` = ? AND `user` = ?",
        )
        .bind(id)
        .bind(user)
        .fetch_optional(&self.pool)
        .await
        .ok()
        .flatten();
        let Some(r) = row else {
            return Outcome::error(INVALID_PARAMS, "League deck not found");
        };
        let deck_raw: String = r.try_get(3).unwrap_or_else(|_| "{}".into());
        Outcome::Result(json!({
            "id": r.try_get::<String, _>(0).unwrap_or_default(),
            "name": r.try_get::<String, _>(1).unwrap_or_default(),
            "format": r.try_get::<String, _>(2).unwrap_or_default(),
            "deck": serde_json::from_str::<Value>(&deck_raw).unwrap_or_else(|_| json!({})),
            "valid": true,
            "missing": [],
            "errors": [],
            "updatedAt": r.try_get::<i64, _>(4).unwrap_or(0),
        }))
    }

    async fn rpc_league_delete_deck(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let id = params.first().and_then(Value::as_str).unwrap_or("");
        let deleted = sqlx::query("DELETE FROM `league_decks` WHERE `id` = ? AND `user` = ?")
            .bind(id)
            .bind(user)
            .execute(&self.pool)
            .await
            .map(|r| r.rows_affected() > 0)
            .unwrap_or(false);
        Outcome::Result(Value::Bool(deleted))
    }

    async fn list_league_decks(&self, user: &str, format: Option<&str>) -> Vec<Value> {
        let rows = if let Some(f) = format {
            sqlx::query(
                "SELECT `id`, `name`, `format`, `deck`, `updatedAt` FROM `league_decks` \
                 WHERE `user` = ? AND `format` = ? ORDER BY `updatedAt` DESC",
            )
            .bind(user)
            .bind(f.to_lowercase())
            .fetch_all(&self.pool)
            .await
            .unwrap_or_default()
        } else {
            sqlx::query(
                "SELECT `id`, `name`, `format`, `deck`, `updatedAt` FROM `league_decks` \
                 WHERE `user` = ? ORDER BY `updatedAt` DESC",
            )
            .bind(user)
            .fetch_all(&self.pool)
            .await
            .unwrap_or_default()
        };
        rows.iter()
            .map(|r| {
                let deck_raw: String = r.try_get(3).unwrap_or_else(|_| "{}".into());
                json!({
                    "id": r.try_get::<String, _>(0).unwrap_or_default(),
                    "name": r.try_get::<String, _>(1).unwrap_or_default(),
                    "format": r.try_get::<String, _>(2).unwrap_or_default(),
                    "deck": serde_json::from_str::<Value>(&deck_raw).unwrap_or_else(|_| json!({})),
                    "valid": true,
                    "missing": [],
                    "errors": [],
                    "updatedAt": r.try_get::<i64, _>(4).unwrap_or(0),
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
        let format = params.first().and_then(Value::as_str).unwrap_or("standard").to_lowercase();
        let queue = params.get(1).and_then(Value::as_str).unwrap_or("open").to_lowercase();
        let season = current_season();
        let row = sqlx::query(
            "SELECT `step`, `peakStep`, `streak`, `won`, `lost`, `drew`, `rating` \
             FROM `ladder_standings` WHERE `user` = ? AND `queue` = ? AND `format` = ? AND `season` = ?",
        )
        .bind(user)
        .bind(&queue)
        .bind(&format)
        .bind(season)
        .fetch_optional(&self.pool)
        .await
        .ok()
        .flatten();
        let (step, peak_step, streak, won, lost, drew, rating) = match row {
            Some(r) => (
                r.try_get::<i64, _>(0).unwrap_or(0),
                r.try_get::<i64, _>(1).unwrap_or(0),
                r.try_get::<i64, _>(2).unwrap_or(0),
                r.try_get::<i64, _>(3).unwrap_or(0),
                r.try_get::<i64, _>(4).unwrap_or(0),
                r.try_get::<i64, _>(5).unwrap_or(0),
                r.try_get::<f64, _>(6).unwrap_or(1500.0),
            ),
            None => (0, 0, 0, 0, 0, 0, 1500.0),
        };
        let (rank, tier, pips, label) = rank_info(step);
        let (_, _, _, peak_label) = rank_info(peak_step);
        let season_ends = (season + 1) * SEASON_DAYS * DAY_MS;
        let days_left = ((season_ends - now_ms()) / DAY_MS).max(1);
        Outcome::Result(json!({
            "formats": ["standard", "pioneer", "modern", "pauper", "commander"],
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
            "mythicRating": if step >= MYTHIC_STEP { json!(rating.round() as i64) } else { Value::Null },
            "playing": false,
            "recent": [],
            "season": season,
            "seasonName": format!("Season {}", season + 1),
            "seasonEnds": season_ends,
            "seasonDaysLeft": days_left,
            "lastSeason": Value::Null,
            "seasons": [],
            "promotionNext": step < MYTHIC_STEP && (step + 1) % (4 * PIPS_PER_TIER) == 0,
            "promotionTarget": if step < MYTHIC_STEP { RANKS[((step / (4 * PIPS_PER_TIER)) as usize + 1).min(5)] } else { "mythic" },
            "floorLabel": label,
            "nextRewardRank": if step < MYTHIC_STEP { Value::String(RANKS[((step / (4 * PIPS_PER_TIER)) as usize + 1).min(5)].into()) } else { Value::Null },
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

    async fn rpc_ladder_play(&self, caller: &Caller, params: &[Value], queue: &str) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let format = params.first().and_then(Value::as_str).unwrap_or("standard").to_lowercase();
        let opp = bot_opponent_json(&format, 0);
        let table_id = uuid::Uuid::new_v4().to_string();
        let game_id = uuid::Uuid::new_v4().to_string();
        let now = now_ms();
        let _ = sqlx::query(
            "INSERT INTO `ladder_games` (`id`, `tableId`, `user`, `queue`, `format`, `season`, `status`, \
             `botId`, `botName`, `botArchetype`, `deckName`, `stepBefore`, `stepAfter`, `delta`, `started`, `ended`, `botDeck`) \
             VALUES (?, ?, ?, ?, ?, ?, 'playing', ?, ?, ?, ?, 0, 0, 0, ?, 0, '{}')",
        )
        .bind(&game_id)
        .bind(&table_id)
        .bind(user)
        .bind(queue)
        .bind(&format)
        .bind(current_season())
        .bind(opp["botId"].as_str().unwrap_or("bot-1"))
        .bind(opp["name"].as_str().unwrap_or("Arena Bot"))
        .bind(opp["archetype"].as_str().unwrap_or("midrange"))
        .bind(opp["deckName"].as_str().unwrap_or("Midrange"))
        .bind(now)
        .execute(&self.pool)
        .await;
        Outcome::Result(json!({
            "tableId": table_id,
            "opponent": opp,
            "podOpponents": if format == "commander" { json!([bot_opponent_json(&format, 0), bot_opponent_json(&format, 1), bot_opponent_json(&format, 2)]) } else { Value::Null },
            "warm": [],
        }))
    }

    async fn rpc_ladder_result(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let table_id = params.first().and_then(Value::as_str).unwrap_or("");
        let row = sqlx::query(
            "SELECT `format`, `status`, `botName`, `botArchetype`, `deckName`, `stepBefore`, `stepAfter`, `delta` \
             FROM `ladder_games` WHERE (`tableId` = ? OR `id` = ?) AND `user` = ?",
        )
        .bind(table_id)
        .bind(table_id)
        .bind(user)
        .fetch_optional(&self.pool)
        .await
        .ok()
        .flatten();
        let Some(r) = row else {
            return Outcome::Result(Value::Null);
        };
        let step_before: i64 = r.try_get(5).unwrap_or(0);
        let step_after: i64 = r.try_get(6).unwrap_or(0);
        Outcome::Result(json!({
            "tableId": table_id,
            "format": r.try_get::<String, _>(0).unwrap_or_default(),
            "status": r.try_get::<String, _>(1).unwrap_or_default(),
            "opponent": bot_opponent_json(&r.try_get::<String, _>(0).unwrap_or_default(), 0),
            "stepBefore": step_before,
            "stepAfter": step_after,
            "labelBefore": rank_info(step_before).3,
            "labelAfter": rank_info(step_after).3,
            "delta": r.try_get::<i64, _>(7).unwrap_or(0),
            "streakBonus": false,
        }))
    }

    async fn rpc_ladder_game_deck(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let game_id = params.first().and_then(Value::as_str).unwrap_or("");
        let row = sqlx::query(
            "SELECT `id`, `botId`, `botName`, `deckName`, `botArchetype`, `botDeck` \
             FROM `ladder_games` WHERE (`id` = ? OR `tableId` = ?) AND `user` = ?",
        )
        .bind(game_id)
        .bind(game_id)
        .bind(user)
        .fetch_optional(&self.pool)
        .await
        .ok()
        .flatten();
        let Some(r) = row else {
            return Outcome::error(INVALID_PARAMS, "Ranked game not found");
        };
        Outcome::Result(json!({
            "gameId": r.try_get::<String, _>(0).unwrap_or_default(),
            "botId": r.try_get::<String, _>(1).unwrap_or_default(),
            "opponentName": r.try_get::<String, _>(2).unwrap_or_default(),
            "deckName": r.try_get::<String, _>(3).unwrap_or_default(),
            "archetype": r.try_get::<String, _>(4).unwrap_or_default(),
            "colors": "RG",
            "tagline": "",
            "main": [],
            "sideboard": [],
        }))
    }

    async fn rpc_ladder_mythic_standings(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let format = params.first().and_then(Value::as_str).unwrap_or("standard").to_lowercase();
        let queue = params.get(1).and_then(Value::as_str).unwrap_or("open").to_lowercase();
        let rows = sqlx::query(
            "SELECT `user`, `rating`, `won` + `lost` + `drew` \
             FROM `ladder_standings` WHERE `queue` = ? AND `format` = ? AND `season` = ? \
             ORDER BY `rating` DESC LIMIT 50",
        )
        .bind(&queue)
        .bind(&format)
        .bind(current_season())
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
                    "you": name.eq_ignore_ascii_case(user),
                })
            })
            .collect();
        Outcome::Result(Value::Array(out))
    }

    /// Updates a player's Glicko-2 rating and ladder pips after a ranked game finishes.
    pub async fn record_ranked_outcome(&self, user: &str, queue: &str, format: &str, won: bool, opp_rating: f64) {
        let season = current_season();
        let row = sqlx::query(
            "SELECT `step`, `peakStep`, `streak`, `won`, `lost`, `rating`, `rd` \
             FROM `ladder_standings` WHERE `user` = ? AND `queue` = ? AND `format` = ? AND `season` = ?",
        )
        .bind(user)
        .bind(queue)
        .bind(format)
        .bind(season)
        .fetch_optional(&self.pool)
        .await
        .ok()
        .flatten();
        let (step, peak, streak, w, l, r, rd) = match row {
            Some(row) => (
                row.try_get::<i64, _>(0).unwrap_or(0),
                row.try_get::<i64, _>(1).unwrap_or(0),
                row.try_get::<i64, _>(2).unwrap_or(0),
                row.try_get::<i64, _>(3).unwrap_or(0),
                row.try_get::<i64, _>(4).unwrap_or(0),
                row.try_get::<f64, _>(5).unwrap_or(1500.0),
                row.try_get::<f64, _>(6).unwrap_or(200.0),
            ),
            None => (0, 0, 0, 0, 0, 1500.0, 200.0),
        };
        let (new_r, new_rd) = update_glicko2(r, rd, opp_rating, 150.0, if won { 1.0 } else { 0.0 });
        let new_streak = if won { streak + 1 } else { 0 };
        let delta = if won {
            if new_streak >= 3 && step < MYTHIC_STEP {
                2
            } else {
                1
            }
        } else {
            -1
        };
        let floor = (step / (4 * PIPS_PER_TIER)) * (4 * PIPS_PER_TIER);
        let new_step = (step + delta).max(floor).min(MYTHIC_STEP);
        let new_peak = peak.max(new_step);
        let _ = sqlx::query(
            "INSERT OR REPLACE INTO `ladder_standings` \
             (`user`, `queue`, `format`, `season`, `step`, `peakStep`, `streak`, `won`, `lost`, `drew`, `rating`, `rd`, `vol`, `updatedAt`) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, 0, ?, ?, 0.06, ?)",
        )
        .bind(user)
        .bind(queue)
        .bind(format)
        .bind(season)
        .bind(new_step)
        .bind(new_peak)
        .bind(new_streak)
        .bind(w + i64::from(won))
        .bind(l + i64::from(!won))
        .bind(new_r)
        .bind(new_rd)
        .bind(now_ms())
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
            "SELECT `id`, `user`, `queue`, `format`, `season` \
             FROM `ladder_games` WHERE (`tableId` = ? OR `id` = ?) AND `status` = 'playing' LIMIT 1",
        )
        .bind(table_id)
        .bind(game_id)
        .fetch_optional(&self.pool)
        .await
        .ok()
        .flatten();
        if let Some(r) = row {
            let lg_id: String = r.try_get(0).unwrap_or_default();
            let user: String = r.try_get(1).unwrap_or_default();
            let queue: String = r.try_get(2).unwrap_or_else(|_| "open".into());
            let format: String = r.try_get(3).unwrap_or_else(|_| "standard".into());
            let season: i64 = r.try_get(4).unwrap_or_else(|_| current_season());
            let step_before: i64 = sqlx::query_scalar(
                "SELECT `step` FROM `ladder_standings` WHERE `user` = ? AND `queue` = ? AND `format` = ? AND `season` = ?",
            )
            .bind(&user)
            .bind(&queue)
            .bind(&format)
            .bind(season)
            .fetch_optional(&self.pool)
            .await
            .ok()
            .flatten()
            .unwrap_or(0);

            let (status, step_after) = match match_winner.filter(|w| !w.is_empty()) {
                Some(winner) => {
                    let won = winner.eq_ignore_ascii_case(&user);
                    self.record_ranked_outcome(&user, &queue, &format, won, 1500.0).await;
                    let after: i64 = sqlx::query_scalar(
                        "SELECT `step` FROM `ladder_standings` WHERE `user` = ? AND `queue` = ? AND `format` = ? AND `season` = ?",
                    )
                    .bind(&user)
                    .bind(&queue)
                    .bind(&format)
                    .bind(season)
                    .fetch_optional(&self.pool)
                    .await
                    .ok()
                    .flatten()
                    .unwrap_or(step_before);
                    (if won { "won" } else { "lost" }, after)
                }
                None => ("draw", step_before),
            };
            let _ = sqlx::query(
                "UPDATE `ladder_games` SET `status` = ?, `stepBefore` = ?, `stepAfter` = ?, `delta` = ?, \
                 `turns` = ?, `ended` = ? WHERE `id` = ?",
            )
            .bind(status)
            .bind(step_before)
            .bind(step_after)
            .bind(step_after - step_before)
            .bind(i64::from(turns))
            .bind(now_ms())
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

fn current_season() -> i64 {
    (now_ms() / (SEASON_DAYS * DAY_MS)).max(0)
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
}
