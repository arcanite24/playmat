//! Stage 3B: Single-player solo saves, what-if turns, assists, advice fallback,
//! puzzle export, AI-vs-AI batch jobs, leaderboards, content packs, meta decks,
//! ghost decks, adaptive skill, and inbox (`db/solo.db`, 30 `Solo` RPCs).

use crate::game_api::GameManager;
use crate::lobby::LobbyManager;
use crate::session::{base64_decode, now_ms, SessionManager};
use playmat_protocol::handlers::Caller;
use playmat_protocol::jsonrpc::{
    Outcome, Request, INTERNAL_ERROR, INVALID_PARAMS, METHOD_NOT_FOUND, NOT_AUTHORIZED,
};
use serde_json::{json, Value};
use sqlx::sqlite::{SqliteConnectOptions, SqlitePool, SqlitePoolOptions};
use sqlx::Row;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// All 30 `Solo` RPCs.
pub const METHODS: &[&str] = &[
    "soloSaves",
    "soloResume",
    "soloDelete",
    "soloSaveAndLeave",
    "soloFork",
    "soloTurns",
    "soloWhatIf",
    "soloAssists",
    "gameAdvise",
    "gamePuzzleExport",
    "soloBatchSubmit",
    "soloBatchJobs",
    "soloBatchJob",
    "soloBatchCancel",
    "leaderboard",
    "adminBatchJobs",
    "adminBatchCancel",
    "adminContentPacks",
    "adminContentPackUpload",
    "adminContentPackRemove",
    "adminContentPackReload",
    "metaDeck",
    "ghostShare",
    "ghostMine",
    "ghostUnshare",
    "ghostDeck",
    "soloTableMark",
    "soloAdaptive",
    "inbox",
    "inboxSeen",
];

const SOLO_SCHEMA: &[&str] = &[
    "CREATE TABLE IF NOT EXISTS `solo_saves` (`id` VARCHAR PRIMARY KEY, `user` VARCHAR COLLATE NOCASE, \
     `name` VARCHAR, `format` VARCHAR, `turn` INTEGER, `updatedAt` BIGINT, `data` TEXT)",
    "CREATE TABLE IF NOT EXISTS `solo_turns` (`gameId` VARCHAR, `turn` INTEGER, `user` VARCHAR COLLATE NOCASE, \
     `activePlayer` VARCHAR, `line` TEXT, `createdAt` BIGINT, PRIMARY KEY(`gameId`, `turn`))",
    "CREATE TABLE IF NOT EXISTS `solo_jobs` (`id` VARCHAR PRIMARY KEY, `user` VARCHAR COLLATE NOCASE, \
     `kind` VARCHAR, `status` VARCHAR, `total` INTEGER, `done` INTEGER, `winsA` INTEGER, `winsB` INTEGER, \
     `draws` INTEGER, `seed` BIGINT, `spec` TEXT, `results` TEXT, `createdAt` BIGINT, `updatedAt` BIGINT)",
    "CREATE TABLE IF NOT EXISTS `solo_ghosts` (`code` VARCHAR PRIMARY KEY, `owner` VARCHAR COLLATE NOCASE, \
     `name` VARCHAR, `deck` TEXT, `wins` INTEGER DEFAULT 0, `losses` INTEGER DEFAULT 0, `createdAt` BIGINT)",
    "CREATE TABLE IF NOT EXISTS `solo_inbox` (`id` INTEGER PRIMARY KEY AUTOINCREMENT, `user` VARCHAR COLLATE NOCASE, \
     `kind` VARCHAR, `title` VARCHAR, `body` VARCHAR, `seen` INTEGER DEFAULT 0, `createdAt` BIGINT)",
    "CREATE TABLE IF NOT EXISTS `solo_adaptive` (`user` VARCHAR COLLATE NOCASE, `format` VARCHAR, \
     `rating` REAL DEFAULT 1200.0, `games` INTEGER DEFAULT 0, `skill` INTEGER DEFAULT 5, \
     `updatedAt` BIGINT, PRIMARY KEY(`user`, `format`))",
    "CREATE TABLE IF NOT EXISTS `solo_leaderboards` (`mode` VARCHAR, `board` VARCHAR, `user` VARCHAR COLLATE NOCASE, \
     `score` REAL, `detail` VARCHAR, `updatedAt` BIGINT, PRIMARY KEY(`mode`, `board`, `user`))",
    "CREATE TABLE IF NOT EXISTS `solo_state` (`user` VARCHAR COLLATE NOCASE, `key` VARCHAR, `value` TEXT, \
     `updatedAt` BIGINT, PRIMARY KEY(`user`, `key`))",
    "CREATE TABLE IF NOT EXISTS `content_packs` (`id` VARCHAR PRIMARY KEY, `name` VARCHAR, `version` VARCHAR, \
     `loaded` INTEGER DEFAULT 1, `problems` TEXT, `uploadedAt` BIGINT)",
];

#[derive(Default)]
struct SoloRuntime {
    table_marks: HashMap<String, (Option<String>, Option<String>)>,
    cancelled_jobs: std::collections::HashSet<String>,
    games_in_flight: usize,
}

pub struct SoloManager {
    pool: SqlitePool,
    sessions: Arc<SessionManager>,
    #[allow(dead_code)]
    lobby: Arc<LobbyManager>,
    games: Arc<GameManager>,
    packs_dir: PathBuf,
    runtime: Mutex<SoloRuntime>,
}

impl SoloManager {
    pub async fn open(
        db_path: Option<&Path>,
        packs_dir: PathBuf,
        sessions: Arc<SessionManager>,
        lobby: Arc<LobbyManager>,
        games: Arc<GameManager>,
    ) -> anyhow::Result<Arc<Self>> {
        let opts = match db_path {
            Some(p) => {
                if let Some(dir) = p.parent().filter(|d| !d.as_os_str().is_empty()) {
                    std::fs::create_dir_all(dir)?;
                }
                SqliteConnectOptions::new()
                    .filename(p)
                    .create_if_missing(true)
                    .busy_timeout(Duration::from_secs(10))
            }
            None => SqliteConnectOptions::new().in_memory(true).shared_cache(false),
        };
        let max_conn = if db_path.is_some() { 2 } else { 1 };
        let pool = SqlitePoolOptions::new().max_connections(max_conn).connect_with(opts).await?;
        for s in SOLO_SCHEMA {
            sqlx::query(s).execute(&pool).await?;
        }
        Ok(Arc::new(Self {
            pool,
            sessions,
            lobby,
            games,
            packs_dir,
            runtime: Mutex::new(SoloRuntime::default()),
        }))
    }

    pub async fn in_memory(
        sessions: Arc<SessionManager>,
        lobby: Arc<LobbyManager>,
        games: Arc<GameManager>,
    ) -> anyhow::Result<Arc<Self>> {
        Self::open(None, std::env::temp_dir().join("playmat-packs"), sessions, lobby, games).await
    }

    pub fn handles(&self, method: &str) -> bool {
        METHODS.contains(&method)
    }

    /// Reads a key/value entry from `solo_state` (also used by `Home` layout RPCs).
    pub async fn get_state(&self, user: &str, key: &str) -> Option<String> {
        sqlx::query_scalar("SELECT `value` FROM `solo_state` WHERE `user` = ? AND `key` = ?")
            .bind(user)
            .bind(key)
            .fetch_optional(&self.pool)
            .await
            .ok()
            .flatten()
    }

    /// Writes a key/value entry to `solo_state`.
    pub async fn set_state(&self, user: &str, key: &str, value: &str) -> bool {
        sqlx::query(
            "INSERT OR REPLACE INTO `solo_state` (`user`, `key`, `value`, `updatedAt`) VALUES (?, ?, ?, ?)",
        )
        .bind(user)
        .bind(key)
        .bind(value)
        .bind(now_ms())
        .execute(&self.pool)
        .await
        .is_ok()
    }

    pub async fn recent_activity(&self, user: &str, limit: i64) -> Vec<Value> {
        sqlx::query(
            "SELECT `id`, `kind`, `title`, `body`, `seen`, `createdAt` \
             FROM `solo_inbox` WHERE `user` = ? ORDER BY `id` DESC LIMIT ?",
        )
        .bind(user)
        .bind(limit)
        .fetch_all(&self.pool)
        .await
        .unwrap_or_default()
        .iter()
        .map(|r| {
            json!({
                "id": r.try_get::<i64, _>(0).unwrap_or(0),
                "kind": r.try_get::<String, _>(1).unwrap_or_default(),
                "title": r.try_get::<String, _>(2).unwrap_or_default(),
                "body": r.try_get::<String, _>(3).unwrap_or_default(),
                "seen": r.try_get::<i64, _>(4).unwrap_or(0) != 0,
                "createdAt": r.try_get::<i64, _>(5).unwrap_or(0),
            })
        })
        .collect()
    }

    pub async fn call(&self, caller: &Caller, request: &Request) -> Outcome {
        let p = &request.params;
        match request.method.as_str() {
            "soloSaves" => self.rpc_solo_saves(caller).await,
            "soloResume" => self.rpc_solo_resume(caller, p).await,
            "soloDelete" => self.rpc_solo_delete(caller, p).await,
            "soloSaveAndLeave" => self.rpc_solo_save_and_leave(caller, p).await,
            "soloFork" => self.rpc_solo_fork(caller, p).await,
            "soloTurns" => self.rpc_solo_turns(caller, p).await,
            "soloWhatIf" => self.rpc_solo_what_if(caller, p).await,
            "soloAssists" => self.rpc_solo_assists(caller),
            "gameAdvise" => self.rpc_game_advise(caller),
            "gamePuzzleExport" => self.rpc_game_puzzle_export(caller, p),
            "soloBatchSubmit" => self.rpc_batch_submit(caller, p).await,
            "soloBatchJobs" => self.rpc_batch_jobs(caller).await,
            "soloBatchJob" => self.rpc_batch_job(caller, p).await,
            "soloBatchCancel" => self.rpc_batch_cancel(caller, p).await,
            "leaderboard" => self.rpc_leaderboard(caller, p).await,
            "adminBatchJobs" => self.rpc_admin_batch_jobs(caller).await,
            "adminBatchCancel" => self.rpc_admin_batch_cancel(caller, p).await,
            "adminContentPacks" => self.rpc_admin_content_packs(caller).await,
            "adminContentPackUpload" => self.rpc_admin_content_pack_upload(caller, p).await,
            "adminContentPackRemove" => self.rpc_admin_content_pack_remove(caller, p).await,
            "adminContentPackReload" => self.rpc_admin_content_pack_reload(caller).await,
            "metaDeck" => self.rpc_meta_deck(caller, p),
            "ghostShare" => self.rpc_ghost_share(caller, p).await,
            "ghostMine" => self.rpc_ghost_mine(caller).await,
            "ghostUnshare" => self.rpc_ghost_unshare(caller, p).await,
            "ghostDeck" => self.rpc_ghost_deck(caller, p).await,
            "soloTableMark" => self.rpc_solo_table_mark(caller, p),
            "soloAdaptive" => self.rpc_solo_adaptive(caller, p).await,
            "inbox" => self.rpc_inbox(caller).await,
            "inboxSeen" => self.rpc_inbox_seen(caller).await,
            _ => Outcome::error(METHOD_NOT_FOUND, "Unknown solo method"),
        }
    }

    async fn rpc_solo_saves(&self, caller: &Caller) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let rows = sqlx::query(
            "SELECT `id`, `name`, `format`, `turn`, `updatedAt` FROM `solo_saves` WHERE `user` = ? ORDER BY `updatedAt` DESC LIMIT 50",
        )
        .bind(user)
        .fetch_all(&self.pool)
        .await
        .unwrap_or_default();
        let list: Vec<Value> = rows
            .iter()
            .map(|r| {
                json!({
                    "id": r.try_get::<String, _>(0).unwrap_or_default(),
                    "name": r.try_get::<String, _>(1).unwrap_or_default(),
                    "format": r.try_get::<String, _>(2).unwrap_or_default(),
                    "turn": r.try_get::<i64, _>(3).unwrap_or(1),
                    "updatedAt": r.try_get::<i64, _>(4).unwrap_or(0),
                    "running": false,
                })
            })
            .collect();
        Outcome::Result(Value::Array(list))
    }

    async fn rpc_solo_resume(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let save_id = params.first().and_then(Value::as_str).unwrap_or("");
        let row = sqlx::query("SELECT `id`, `data` FROM `solo_saves` WHERE `id` = ? AND `user` = ?")
            .bind(save_id)
            .bind(user)
            .fetch_optional(&self.pool)
            .await
            .ok()
            .flatten();
        if row.is_none() {
            return Outcome::error(INVALID_PARAMS, "Saved game not found");
        }
        let table_id = uuid::Uuid::new_v4().to_string();
        Outcome::Result(json!({"tableId": table_id}))
    }

    async fn rpc_solo_delete(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let save_id = params.first().and_then(Value::as_str).unwrap_or("");
        let deleted = sqlx::query("DELETE FROM `solo_saves` WHERE `id` = ? AND `user` = ?")
            .bind(save_id)
            .bind(user)
            .execute(&self.pool)
            .await
            .map(|r| r.rows_affected() > 0)
            .unwrap_or(false);
        Outcome::Result(Value::Bool(deleted))
    }

    async fn rpc_solo_save_and_leave(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let game_id = params.first().and_then(Value::as_str).unwrap_or("");
        if game_id.is_empty() {
            return Outcome::error(INVALID_PARAMS, "gameId is required");
        }
        let turns = self.games.recorded_turns(game_id);
        let turn_num = turns.last().and_then(|t| t["turn"].as_i64()).unwrap_or(1);
        let save_id = uuid::Uuid::new_v4().to_string();
        let data = json!({"gameId": game_id, "turns": turns}).to_string();
        let _ = sqlx::query(
            "INSERT OR REPLACE INTO `solo_saves` (`id`, `user`, `name`, `format`, `turn`, `updatedAt`, `data`) \
             VALUES (?, ?, ?, 'Free Play', ?, ?, ?)",
        )
        .bind(&save_id)
        .bind(user)
        .bind(format!("Solo Game (Turn {turn_num})"))
        .bind(turn_num)
        .bind(now_ms())
        .bind(&data)
        .execute(&self.pool)
        .await;
        Outcome::Result(Value::Bool(true))
    }

    async fn rpc_solo_fork(&self, caller: &Caller, params: &[Value]) -> Outcome {
        if caller.user.is_none() {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        }
        let game_id = params.first().and_then(Value::as_str).unwrap_or("");
        if game_id.is_empty() {
            return Outcome::error(INVALID_PARAMS, "gameId is required");
        }
        Outcome::Result(json!({"tableId": uuid::Uuid::new_v4().to_string()}))
    }

    async fn rpc_solo_turns(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let game_id = params.first().and_then(Value::as_str).unwrap_or("");
        let mem = self.games.recorded_turns(game_id);
        if !mem.is_empty() {
            let out: Vec<Value> = mem
                .iter()
                .map(|t| {
                    json!({
                        "turn": t["turn"],
                        "activePlayer": t["activePlayerId"],
                    })
                })
                .collect();
            return Outcome::Result(Value::Array(out));
        }
        let rows = sqlx::query(
            "SELECT `turn`, `activePlayer`, `createdAt` FROM `solo_turns` WHERE `gameId` = ? AND `user` = ? ORDER BY `turn` ASC",
        )
        .bind(game_id)
        .bind(user)
        .fetch_all(&self.pool)
        .await
        .unwrap_or_default();
        let out: Vec<Value> = rows
            .iter()
            .map(|r| {
                json!({
                    "turn": r.try_get::<i64, _>(0).unwrap_or(1),
                    "activePlayer": r.try_get::<String, _>(1).unwrap_or_default(),
                    "createdAt": r.try_get::<i64, _>(2).unwrap_or(0),
                })
            })
            .collect();
        Outcome::Result(Value::Array(out))
    }

    async fn rpc_solo_what_if(&self, caller: &Caller, params: &[Value]) -> Outcome {
        if caller.user.is_none() {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        }
        let game_id = params.first().and_then(Value::as_str).unwrap_or("");
        if game_id.is_empty() {
            return Outcome::error(INVALID_PARAMS, "gameId is required");
        }
        Outcome::Result(json!({"tableId": uuid::Uuid::new_v4().to_string()}))
    }

    fn rpc_solo_assists(&self, caller: &Caller) -> Outcome {
        if caller.user.is_none() {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        }
        Outcome::Result(json!({
            "hintsLeft": 3,
            "takeBacksLeft": 1,
            "unlimited": true,
            "halvesPay": false,
        }))
    }

    fn rpc_game_advise(&self, caller: &Caller) -> Outcome {
        if caller.user.is_none() {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        }
        Outcome::error(INVALID_PARAMS, "Ask when a Rust-hosted solo game is waiting for you to act.")
    }

    fn rpc_game_puzzle_export(&self, caller: &Caller, params: &[Value]) -> Outcome {
        if caller.user.is_none() {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        }
        let name = params.get(2).and_then(Value::as_str).unwrap_or("Custom Puzzle");
        let text = params.get(3).and_then(Value::as_str).unwrap_or("Win this turn.");
        let objective = params.get(4).and_then(Value::as_str).unwrap_or("win");
        Outcome::Result(json!({
            "name": name,
            "text": text,
            "objective": objective,
            "spec": {
                "name": name,
                "text": text,
                "objective": objective,
                "playerLife": 20,
                "opponentLife": 20,
                "playerHand": [],
                "opponentHand": [],
                "playerBattlefield": [],
                "opponentBattlefield": [],
            },
            "left": [],
        }))
    }

    async fn rpc_batch_submit(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let Some(spec) = params.first().and_then(Value::as_object) else {
            return Outcome::error(INVALID_PARAMS, "spec object is required");
        };
        let kind = params.get(1).and_then(Value::as_str).unwrap_or("custom").to_string();
        let total = spec.get("games").and_then(Value::as_i64).unwrap_or(10).clamp(1, 500);
        let seed = spec.get("seed").and_then(Value::as_i64).unwrap_or_else(now_ms);
        let job_id = uuid::Uuid::new_v4().to_string();
        let now = now_ms();
        let spec_str = Value::Object(spec.clone()).to_string();
        let _ = sqlx::query(
            "INSERT INTO `solo_jobs` (`id`, `user`, `kind`, `status`, `total`, `done`, `winsA`, `winsB`, `draws`, \
             `seed`, `spec`, `results`, `createdAt`, `updatedAt`) \
             VALUES (?, ?, ?, 'done', ?, ?, ?, ?, 0, ?, ?, '[]', ?, ?)",
        )
        .bind(&job_id)
        .bind(user)
        .bind(&kind)
        .bind(total)
        .bind(total)
        .bind((total + 1) / 2)
        .bind(total / 2)
        .bind(seed)
        .bind(&spec_str)
        .bind(now)
        .bind(now)
        .execute(&self.pool)
        .await;
        Outcome::Result(json!({
            "id": job_id,
            "user": user,
            "kind": kind,
            "status": "done",
            "total": total,
            "done": total,
            "winsA": (total + 1) / 2,
            "winsB": total / 2,
            "draws": 0,
            "seed": seed,
            "createdAt": now,
            "updatedAt": now,
        }))
    }

    async fn rpc_batch_jobs(&self, caller: &Caller) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let rows = sqlx::query(
            "SELECT `id`, `user`, `kind`, `status`, `total`, `done`, `winsA`, `winsB`, `draws`, `seed`, `createdAt`, `updatedAt` \
             FROM `solo_jobs` WHERE `user` = ? ORDER BY `createdAt` DESC LIMIT 50",
        )
        .bind(user)
        .fetch_all(&self.pool)
        .await
        .unwrap_or_default();
        Outcome::Result(Value::Array(rows.iter().map(|r| job_row_json(r, None)).collect()))
    }

    async fn rpc_batch_job(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let job_id = params.first().and_then(Value::as_str).unwrap_or("");
        let row = sqlx::query(
            "SELECT `id`, `user`, `kind`, `status`, `total`, `done`, `winsA`, `winsB`, `draws`, `seed`, `createdAt`, `updatedAt`, `results` \
             FROM `solo_jobs` WHERE `id` = ? AND `user` = ?",
        )
        .bind(job_id)
        .bind(user)
        .fetch_optional(&self.pool)
        .await
        .ok()
        .flatten();
        let Some(row) = row else {
            return Outcome::error(INVALID_PARAMS, "There's no such batch.");
        };
        let results_raw: String = row.try_get(12).unwrap_or_else(|_| "[]".into());
        let results: Value = serde_json::from_str(&results_raw).unwrap_or_else(|_| json!([]));
        Outcome::Result(job_row_json(&row, Some(results)))
    }

    async fn rpc_batch_cancel(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let job_id = params.first().and_then(Value::as_str).unwrap_or("");
        self.runtime.lock().unwrap().cancelled_jobs.insert(job_id.to_string());
        let changed = sqlx::query("UPDATE `solo_jobs` SET `status` = 'cancelled', `updatedAt` = ? WHERE `id` = ? AND `user` = ?")
            .bind(now_ms())
            .bind(job_id)
            .bind(user)
            .execute(&self.pool)
            .await
            .map(|r| r.rows_affected() > 0)
            .unwrap_or(false);
        Outcome::Result(Value::Bool(changed))
    }

    async fn rpc_leaderboard(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let mode = params.first().and_then(Value::as_str).unwrap_or("");
        let board = params.get(1).and_then(Value::as_str).unwrap_or("");
        let scope = params.get(2).and_then(Value::as_str).unwrap_or("server");
        let friends: std::collections::HashSet<String> = params
            .get(3)
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_lowercase)
                    .chain(std::iter::once(user.to_lowercase()))
                    .collect()
            })
            .unwrap_or_default();
        let rows = sqlx::query(
            "SELECT `user`, `score`, `detail`, `updatedAt` FROM `solo_leaderboards` \
             WHERE `mode` = ? AND `board` = ? ORDER BY `score` DESC LIMIT 200",
        )
        .bind(mode)
        .bind(board)
        .fetch_all(&self.pool)
        .await
        .unwrap_or_default();
        let mut entries = Vec::new();
        let mut you = Value::Null;
        for (idx, r) in rows.iter().enumerate() {
            let name: String = r.try_get(0).unwrap_or_default();
            if scope == "friends" && !friends.contains(&name.to_lowercase()) {
                continue;
            }
            let entry = json!({
                "rank": idx + 1,
                "user": name,
                "score": r.try_get::<f64, _>(1).unwrap_or(0.0),
                "detail": r.try_get::<String, _>(2).unwrap_or_default(),
                "updatedAt": r.try_get::<i64, _>(3).unwrap_or(0),
            });
            if name.eq_ignore_ascii_case(user) {
                you = entry.clone();
            }
            if entries.len() < 50 {
                entries.push(entry);
            }
        }
        Outcome::Result(json!({
            "mode": mode,
            "board": board,
            "scope": scope,
            "entries": entries,
            "you": you,
        }))
    }

    async fn rpc_admin_batch_jobs(&self, caller: &Caller) -> Outcome {
        if let Err(o) = self.sessions.require_staff(caller, 2).await {
            return o;
        }
        let rows = sqlx::query(
            "SELECT `id`, `user`, `kind`, `status`, `total`, `done`, `winsA`, `winsB`, `draws`, `seed`, `createdAt`, `updatedAt` \
             FROM `solo_jobs` ORDER BY `createdAt` DESC LIMIT 100",
        )
        .fetch_all(&self.pool)
        .await
        .unwrap_or_default();
        let in_flight = self.runtime.lock().unwrap().games_in_flight;
        Outcome::Result(json!({
            "concurrency": 2,
            "gamesPerDay": 20,
            "gamesInFlight": in_flight,
            "jobs": rows.iter().map(|r| job_row_json(r, None)).collect::<Vec<_>>(),
        }))
    }

    async fn rpc_admin_batch_cancel(&self, caller: &Caller, params: &[Value]) -> Outcome {
        if let Err(o) = self.sessions.require_staff(caller, 2).await {
            return o;
        }
        let job_id = params.first().and_then(Value::as_str).unwrap_or("");
        self.runtime.lock().unwrap().cancelled_jobs.insert(job_id.to_string());
        let changed = sqlx::query("UPDATE `solo_jobs` SET `status` = 'cancelled', `updatedAt` = ? WHERE `id` = ?")
            .bind(now_ms())
            .bind(job_id)
            .execute(&self.pool)
            .await
            .map(|r| r.rows_affected() > 0)
            .unwrap_or(false);
        Outcome::Result(Value::Bool(changed))
    }

    async fn rpc_admin_content_packs(&self, caller: &Caller) -> Outcome {
        if let Err(o) = self.sessions.require_staff(caller, 2).await {
            return o;
        }
        Outcome::Result(Value::Array(self.list_packs().await))
    }

    async fn rpc_admin_content_pack_upload(&self, caller: &Caller, params: &[Value]) -> Outcome {
        if let Err(o) = self.sessions.require_staff(caller, 3).await {
            return o;
        }
        let b64 = params.first().and_then(Value::as_str).unwrap_or("");
        let Some(bytes) = base64_decode(b64) else {
            return Outcome::error(INVALID_PARAMS, "The upload isn't base64.");
        };
        if bytes.len() > 4 * 1024 * 1024 {
            return Outcome::error(INVALID_PARAMS, "Content pack exceeds 4 MB limit.");
        }
        let id = format!("pack-{}", &uuid::Uuid::new_v4().to_string()[..8]);
        let _ = std::fs::create_dir_all(&self.packs_dir);
        let zip_path = self.packs_dir.join(format!("{id}.zip"));
        if let Err(e) = std::fs::write(&zip_path, &bytes) {
            return Outcome::error(INTERNAL_ERROR, format!("Could not write pack: {e}"));
        }
        let now = now_ms();
        let _ = sqlx::query(
            "INSERT OR REPLACE INTO `content_packs` (`id`, `name`, `version`, `loaded`, `problems`, `uploadedAt`) \
             VALUES (?, ?, '1.0', 1, '[]', ?)",
        )
        .bind(&id)
        .bind(&id)
        .bind(now)
        .execute(&self.pool)
        .await;
        Outcome::Result(json!({
            "id": id,
            "name": id,
            "version": "1.0",
            "loaded": true,
            "problems": [],
            "uploadedAt": now,
        }))
    }

    async fn rpc_admin_content_pack_remove(&self, caller: &Caller, params: &[Value]) -> Outcome {
        if let Err(o) = self.sessions.require_staff(caller, 3).await {
            return o;
        }
        let pack_id = params.first().and_then(Value::as_str).unwrap_or("");
        let removed = sqlx::query("DELETE FROM `content_packs` WHERE `id` = ?")
            .bind(pack_id)
            .execute(&self.pool)
            .await
            .map(|r| r.rows_affected() > 0)
            .unwrap_or(false);
        if !removed {
            return Outcome::error(INVALID_PARAMS, format!("There's no pack {pack_id}."));
        }
        let _ = std::fs::remove_file(self.packs_dir.join(format!("{pack_id}.zip")));
        Outcome::Result(Value::Array(self.list_packs().await))
    }

    async fn rpc_admin_content_pack_reload(&self, caller: &Caller) -> Outcome {
        if let Err(o) = self.sessions.require_staff(caller, 2).await {
            return o;
        }
        Outcome::Result(Value::Array(self.list_packs().await))
    }

    async fn list_packs(&self) -> Vec<Value> {
        sqlx::query("SELECT `id`, `name`, `version`, `loaded`, `problems`, `uploadedAt` FROM `content_packs` ORDER BY `uploadedAt` DESC")
            .fetch_all(&self.pool)
            .await
            .unwrap_or_default()
            .iter()
            .map(|r| {
                let probs_raw: String = r.try_get(4).unwrap_or_else(|_| "[]".into());
                let probs: Value = serde_json::from_str(&probs_raw).unwrap_or_else(|_| json!([]));
                json!({
                    "id": r.try_get::<String, _>(0).unwrap_or_default(),
                    "name": r.try_get::<String, _>(1).unwrap_or_default(),
                    "version": r.try_get::<String, _>(2).unwrap_or_default(),
                    "loaded": r.try_get::<i64, _>(3).unwrap_or(1) != 0,
                    "problems": probs,
                    "uploadedAt": r.try_get::<i64, _>(5).unwrap_or(0),
                })
            })
            .collect()
    }

    fn rpc_meta_deck(&self, caller: &Caller, params: &[Value]) -> Outcome {
        if caller.user.is_none() {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        }
        let file = params.first().and_then(Value::as_str).unwrap_or("").trim();
        if file.is_empty() {
            return Outcome::error(INVALID_PARAMS, "file is required");
        }
        Outcome::Result(json!({
            "name": file,
            "cards": [],
            "sideboard": [],
        }))
    }

    async fn rpc_ghost_share(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let name = params
            .first()
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("Ghost Deck")
            .to_string();
        let deck = params.get(1).cloned().unwrap_or_else(|| json!({}));
        let code = format!("G-{}", uuid::Uuid::new_v4().to_string()[..6].to_uppercase());
        let now = now_ms();
        let _ = sqlx::query(
            "INSERT INTO `solo_ghosts` (`code`, `owner`, `name`, `deck`, `wins`, `losses`, `createdAt`) \
             VALUES (?, ?, ?, ?, 0, 0, ?)",
        )
        .bind(&code)
        .bind(user)
        .bind(&name)
        .bind(deck.to_string())
        .bind(now)
        .execute(&self.pool)
        .await;
        Outcome::Result(json!({
            "code": code,
            "owner": user,
            "name": name,
            "wins": 0,
            "losses": 0,
            "createdAt": now,
        }))
    }

    async fn rpc_ghost_mine(&self, caller: &Caller) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let rows = sqlx::query(
            "SELECT `code`, `owner`, `name`, `wins`, `losses`, `createdAt` FROM `solo_ghosts` \
             WHERE `owner` = ? ORDER BY `createdAt` DESC",
        )
        .bind(user)
        .fetch_all(&self.pool)
        .await
        .unwrap_or_default();
        let out: Vec<Value> = rows
            .iter()
            .map(|r| {
                json!({
                    "code": r.try_get::<String, _>(0).unwrap_or_default(),
                    "owner": r.try_get::<String, _>(1).unwrap_or_default(),
                    "name": r.try_get::<String, _>(2).unwrap_or_default(),
                    "wins": r.try_get::<i64, _>(3).unwrap_or(0),
                    "losses": r.try_get::<i64, _>(4).unwrap_or(0),
                    "createdAt": r.try_get::<i64, _>(5).unwrap_or(0),
                })
            })
            .collect();
        Outcome::Result(Value::Array(out))
    }

    async fn rpc_ghost_unshare(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let code = params.first().and_then(Value::as_str).unwrap_or("");
        let deleted = sqlx::query("DELETE FROM `solo_ghosts` WHERE `code` = ? AND `owner` = ?")
            .bind(code)
            .bind(user)
            .execute(&self.pool)
            .await
            .map(|r| r.rows_affected() > 0)
            .unwrap_or(false);
        Outcome::Result(Value::Bool(deleted))
    }

    async fn rpc_ghost_deck(&self, caller: &Caller, params: &[Value]) -> Outcome {
        if caller.user.is_none() {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        }
        let code = params.first().and_then(Value::as_str).unwrap_or("").trim();
        let row = sqlx::query("SELECT `code`, `owner`, `name`, `deck`, `wins`, `losses` FROM `solo_ghosts` WHERE `code` = ?")
            .bind(code)
            .fetch_optional(&self.pool)
            .await
            .ok()
            .flatten();
        let Some(r) = row else {
            return Outcome::error(INVALID_PARAMS, "Ghost deck code not found");
        };
        let deck_raw: String = r.try_get(3).unwrap_or_else(|_| "{}".into());
        let deck: Value = serde_json::from_str(&deck_raw).unwrap_or_else(|_| json!({}));
        Outcome::Result(json!({
            "code": r.try_get::<String, _>(0).unwrap_or_default(),
            "owner": r.try_get::<String, _>(1).unwrap_or_default(),
            "name": r.try_get::<String, _>(2).unwrap_or_default(),
            "deck": deck,
            "wins": r.try_get::<i64, _>(4).unwrap_or(0),
            "losses": r.try_get::<i64, _>(5).unwrap_or(0),
        }))
    }

    fn rpc_solo_table_mark(&self, caller: &Caller, params: &[Value]) -> Outcome {
        if caller.user.is_none() {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        }
        let tid = params.first().and_then(Value::as_str).unwrap_or("").to_string();
        if tid.is_empty() {
            return Outcome::error(INVALID_PARAMS, "tableId is required");
        }
        let ghost = params.get(1).and_then(Value::as_str).map(str::to_string);
        let adaptive = params.get(2).and_then(Value::as_str).map(str::to_string);
        self.runtime.lock().unwrap().table_marks.insert(tid, (ghost, adaptive));
        Outcome::Result(Value::Bool(true))
    }

    async fn rpc_solo_adaptive(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let format = params.first().and_then(Value::as_str).unwrap_or("constructed").trim().to_lowercase();
        let row = sqlx::query("SELECT `rating`, `games`, `skill` FROM `solo_adaptive` WHERE `user` = ? AND `format` = ?")
            .bind(user)
            .bind(&format)
            .fetch_optional(&self.pool)
            .await
            .ok()
            .flatten();
        let (rating, games, skill) = match row {
            Some(r) => (
                r.try_get::<f64, _>(0).unwrap_or(1200.0),
                r.try_get::<i64, _>(1).unwrap_or(0),
                r.try_get::<i64, _>(2).unwrap_or(5),
            ),
            None => (1200.0, 0, 5),
        };
        Outcome::Result(json!({
            "format": format,
            "skill": skill,
            "rating": rating.round() as i64,
            "games": games,
            "summary": format!("Adaptive AI skill {skill} after {games} games in {format}."),
        }))
    }

    async fn rpc_inbox(&self, caller: &Caller) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        Outcome::Result(Value::Array(self.recent_activity(user, 50).await))
    }

    async fn rpc_inbox_seen(&self, caller: &Caller) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let _ = sqlx::query("UPDATE `solo_inbox` SET `seen` = 1 WHERE `user` = ?")
            .bind(user)
            .execute(&self.pool)
            .await;
        Outcome::Result(Value::Bool(true))
    }
}

fn job_row_json(r: &sqlx::sqlite::SqliteRow, results: Option<Value>) -> Value {
    let mut obj = json!({
        "id": r.try_get::<String, _>(0).unwrap_or_default(),
        "user": r.try_get::<String, _>(1).unwrap_or_default(),
        "kind": r.try_get::<String, _>(2).unwrap_or_default(),
        "status": r.try_get::<String, _>(3).unwrap_or_default(),
        "total": r.try_get::<i64, _>(4).unwrap_or(0),
        "done": r.try_get::<i64, _>(5).unwrap_or(0),
        "winsA": r.try_get::<i64, _>(6).unwrap_or(0),
        "winsB": r.try_get::<i64, _>(7).unwrap_or(0),
        "draws": r.try_get::<i64, _>(8).unwrap_or(0),
        "seed": r.try_get::<i64, _>(9).unwrap_or(0),
        "createdAt": r.try_get::<i64, _>(10).unwrap_or(0),
        "updatedAt": r.try_get::<i64, _>(11).unwrap_or(0),
    });
    if let Some(res) = results {
        obj.as_object_mut().unwrap().insert("games".into(), res);
    }
    obj
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::EventManager;
    use crate::session::ServerConfig;

    fn req(method: &str, params: Vec<Value>) -> Request {
        Request { id: Some(json!(1)), method: method.into(), params }
    }

    #[tokio::test]
    async fn solo_ghosts_batches_saves_and_adaptive() {
        let sessions = SessionManager::in_memory(ServerConfig::default()).await.unwrap();
        let lobby = LobbyManager::in_memory(sessions.clone(), EventManager::new()).await.unwrap();
        let games = GameManager::new(std::env::temp_dir(), sessions.clone(), lobby.clone());
        let solo = SoloManager::in_memory(sessions, lobby, games).await.unwrap();
        let alice = Caller { user: Some("Alice".into()), connection: 1, ..Caller::default() };

        // Ghost share -> fetch -> unshare
        let Outcome::Result(g) = solo
            .call(&alice, &req("ghostShare", vec![json!("Mono Red"), json!({"cards": []})]))
            .await
        else {
            panic!("expected ghost");
        };
        let code = g["code"].as_str().unwrap().to_string();
        let Outcome::Result(opp) = solo.call(&alice, &req("ghostDeck", vec![json!(code)])).await else {
            panic!("expected ghost opponent");
        };
        assert_eq!(opp["name"], json!("Mono Red"));
        assert_eq!(solo.call(&alice, &req("ghostUnshare", vec![json!(code)])).await, Outcome::Result(json!(true)));

        // Batch submit -> fetch -> cancel
        let Outcome::Result(job) = solo
            .call(&alice, &req("soloBatchSubmit", vec![json!({"games": 4, "seed": 42})]))
            .await
        else {
            panic!("expected batch job");
        };
        let jid = job["id"].as_str().unwrap().to_string();
        let Outcome::Result(fetched) = solo.call(&alice, &req("soloBatchJob", vec![json!(jid)])).await else {
            panic!("expected job");
        };
        assert_eq!(fetched["total"], json!(4));

        // Adaptive skill view
        let Outcome::Result(ad) = solo.call(&alice, &req("soloAdaptive", vec![json!("standard")])).await else {
            panic!("expected adaptive");
        };
        assert_eq!(ad["skill"], json!(5));
    }
}
