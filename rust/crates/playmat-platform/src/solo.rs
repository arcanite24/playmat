//! Stage 3B: Single-player solo saves, what-if turns, assists, advice fallback,
//! puzzle export, AI-vs-AI batch jobs, leaderboards, content packs, meta decks,
//! ghost decks, adaptive skill, and inbox (`db/solo.db`, 30 `Solo` RPCs).

use crate::game_api::GameManager;
use crate::lobby::{LobbyManager, SeatLaunch, TableEntry};
use crate::session::{base64_decode, now_ms, SessionManager};
use playmat_protocol::handlers::Caller;
use playmat_protocol::jsonrpc::{Outcome, Request, INTERNAL_ERROR, INVALID_PARAMS, METHOD_NOT_FOUND, NOT_AUTHORIZED};
use serde_json::{json, Value};
use sqlx::sqlite::{SqliteConnectOptions, SqlitePool, SqlitePoolOptions};
use sqlx::Row;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;
use tracing::{info, warn};

/// One AI seat in a simulated batch or tournament game.
#[derive(Clone, Debug)]
pub struct SimSeat {
    pub name: String,
    pub deck: Vec<String>,
    pub commanders: Vec<String>,
    pub sideboard: Vec<String>,
    pub skill: u32,
    pub ai_type: String,
}

/// Request to simulate one AI-vs-AI game via `playmat-ai` and `playmat-engine`.
#[derive(Clone, Debug)]
pub struct SimGameRequest {
    pub game_type: String,
    pub seats: Vec<SimSeat>,
    pub seed: i64,
    pub max_turns: u32,
}

/// Outcome of one simulated AI-vs-AI game.
#[derive(Clone, Debug)]
pub struct SimGameResult {
    /// Winning seat index (0-based), or None for a draw / error.
    pub winner: Option<usize>,
    /// Starting player seat index (0-based).
    pub first: usize,
    pub turns: u32,
    pub life_by_seat: Vec<i32>,
    pub error: Option<String>,
}

/// Bridge implemented by `playmat-gateway` (`host::Hosts`) to run real `playmat-ai` games
/// and snapshot live `HostedGame` state for `gamePuzzleExport`.
pub trait HostRuntime: Send + Sync {
    fn simulate_game(&self, req: SimGameRequest, cancelled: Arc<AtomicBool>) -> SimGameResult;

    fn export_puzzle(
        &self,
        game_id: &str,
        user: &str,
        name: Option<&str>,
        text: Option<&str>,
        objective: Option<&str>,
    ) -> Result<Value, String>;
}

const MAX_BATCH_GAMES_PER_JOB: i64 = 500;
const MAX_BATCH_TURNS: i64 = 60;
const MAX_BATCH_SEATS: usize = 6;
const MAX_OPEN_BATCH_JOBS: i64 = 3;
const MAX_KEPT_CLOSEST: usize = 5;
/// A player's newest games whose turns are kept to be played again, and for how long (`SoloGames.LINES_PER_USER`,
/// `LINE_RETENTION_MS`)
const LINES_PER_USER: i64 = 5;
const LINE_RETENTION_MS: i64 = 7 * 24 * 60 * 60 * 1000;
/// How often recording a turn also removes old ones
const PRUNE_EVERY_MS: i64 = 60 * 60 * 1000;
const COMMANDER_POD: &str = "Commander Free For All";

const COMPANION_CARDS: &[&str] = &[
    "Gyruda, Doom of Depths",
    "Jegantha, the Wellspring",
    "Kaheera, the Orphanguard",
    "Keruga, the Macrosage",
    "Lurrus of the Dream-Den",
    "Lutri, the Spellchaser",
    "Obosh, the Preypiercer",
    "Umori, the Collector",
    "Yorion, Sky Nomad",
    "Zirda, the Dawnwaker",
];

fn expand_deck_section(deck: Option<&Value>, field: &str) -> Vec<String> {
    let mut out = Vec::new();
    let Some(arr) = deck.and_then(|d| d.get(field)).and_then(Value::as_array) else {
        return out;
    };
    let cap = crate::validate::MAX_CARDS_PER_DECK;
    for entry in arr {
        if out.len() >= cap {
            break;
        }
        if let Some(name) = entry.as_str() {
            let trimmed = name.trim();
            if !trimmed.is_empty() {
                out.push(trimmed.to_string());
            }
        } else if let Some(obj) = entry.as_object() {
            let Some(name) = obj
                .get("cardName")
                .or_else(|| obj.get("name"))
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
            else {
                continue;
            };
            let amount =
                obj.get("amount").or_else(|| obj.get("count")).and_then(Value::as_i64).unwrap_or(1).clamp(0, 100);
            for _ in 0..amount {
                if out.len() >= cap {
                    break;
                }
                out.push(name.to_string());
            }
        }
    }
    out
}

/// Extracts `(main_deck, commanders, sideboard)` card names from a `DeckCardLists` JSON value.
pub(crate) fn extract_sim_deck(
    deck: Option<&Value>,
    commander_format: bool,
) -> (Vec<String>, Vec<String>, Vec<String>) {
    let mut cards = expand_deck_section(deck, "cards");
    if cards.is_empty() {
        cards = expand_deck_section(deck, "main");
    }
    let mut commanders = expand_deck_section(deck, "commanders");
    let has_explicit_commanders = !commanders.is_empty();
    let raw_side = expand_deck_section(deck, "sideboard");
    let mut sideboard = Vec::new();
    for card in raw_side {
        if !has_explicit_commanders
            && commander_format
            && !COMPANION_CARDS.iter().any(|c| c.eq_ignore_ascii_case(&card))
        {
            commanders.push(card);
        } else {
            sideboard.push(card);
        }
    }
    (cards, commanders, sideboard)
}

fn seat_letter(idx: usize) -> String {
    char::from(b'A'.saturating_add(idx as u8)).to_string()
}

fn default_batch_deck(idx: usize, commander: bool) -> (Vec<String>, Vec<String>) {
    let push_n = |out: &mut Vec<String>, name: &str, count: usize| {
        for _ in 0..count {
            out.push(name.to_string());
        }
    };
    let mut cards = Vec::new();
    if commander {
        let (cmdr, land, c1, c2, c3, c4) = match idx % 4 {
            0 => ("Krenko, Mob Boss", "Mountain", "Raging Goblin", "Goblin Piker", "Lightning Bolt", "Shock"),
            1 => ("Talrand, Sky Summoner", "Island", "Wind Drake", "Air Elemental", "Unsummon", "Opt"),
            2 => (
                "Meren of Clan Nel Toth",
                "Swamp",
                "Walking Corpse",
                "Vampire Nighthawk",
                "Doom Blade",
                "Sign in Blood",
            ),
            _ => ("Ghalta, Primal Hunger", "Forest", "Llanowar Elves", "Grizzly Bears", "Giant Growth", "Craw Wurm"),
        };
        push_n(&mut cards, land, 38);
        push_n(&mut cards, c1, 16);
        push_n(&mut cards, c2, 15);
        push_n(&mut cards, c3, 15);
        push_n(&mut cards, c4, 15);
        return (cards, vec![cmdr.to_string()]);
    }
    match idx % 2 {
        0 => {
            push_n(&mut cards, "Mountain", 24);
            push_n(&mut cards, "Raging Goblin", 4);
            push_n(&mut cards, "Goblin Piker", 4);
            push_n(&mut cards, "Monastery Swiftspear", 4);
            push_n(&mut cards, "Hill Giant", 4);
            push_n(&mut cards, "Shivan Dragon", 4);
            push_n(&mut cards, "Lightning Bolt", 4);
            push_n(&mut cards, "Shock", 4);
            push_n(&mut cards, "Lava Spike", 4);
            push_n(&mut cards, "Searing Spear", 4);
        }
        _ => {
            push_n(&mut cards, "Forest", 24);
            push_n(&mut cards, "Llanowar Elves", 4);
            push_n(&mut cards, "Elvish Mystic", 4);
            push_n(&mut cards, "Grizzly Bears", 4);
            push_n(&mut cards, "Leatherback Baloth", 4);
            push_n(&mut cards, "Giant Growth", 4);
            push_n(&mut cards, "Rampant Growth", 4);
            push_n(&mut cards, "Craw Wurm", 4);
            push_n(&mut cards, "Elvish Visionary", 4);
            push_n(&mut cards, "Overrun", 4);
        }
    }
    (cards, Vec::new())
}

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
    // finds each player's games without reading the lines
    "CREATE INDEX IF NOT EXISTS `solo_turns_games` ON `solo_turns` (`user`, `gameId`, `createdAt`)",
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
    "CREATE TABLE IF NOT EXISTS `mined_puzzles` (`id` TEXT PRIMARY KEY, `created` INTEGER NOT NULL, \
     `user` TEXT, `depth` INTEGER NOT NULL, `source` TEXT, `puzzle` TEXT NOT NULL)",
    "CREATE TABLE IF NOT EXISTS `scores` (`mode` TEXT NOT NULL, `board` TEXT NOT NULL, `user` TEXT NOT NULL, \
     `v1` INTEGER, `v2` INTEGER, `attempts` INTEGER NOT NULL DEFAULT 1, `detail` TEXT, `at` INTEGER NOT NULL, \
     PRIMARY KEY (`mode`, `board`, `user`))",
];

#[derive(Default)]
struct SoloRuntime {
    table_marks: HashMap<String, (Option<String>, Option<String>)>,
    cancel_flags: HashMap<String, Arc<AtomicBool>>,
}

type ReloadHook = Arc<dyn Fn() -> Vec<crate::career_content::ContentPackReport> + Send + Sync>;

pub struct SoloManager {
    pool: SqlitePool,
    sessions: Arc<SessionManager>,
    lobby: Arc<LobbyManager>,
    games: Arc<GameManager>,
    packs_dir: PathBuf,
    java_batches: bool,
    runtime: Arc<Mutex<SoloRuntime>>,
    games_in_flight: Arc<AtomicUsize>,
    /// when old turns were last removed
    turns_pruned_at: AtomicI64,
    host_runtime: RwLock<Option<Arc<dyn HostRuntime>>>,
    reload_hooks: Mutex<Vec<ReloadHook>>,
    career_data: RwLock<Option<Arc<crate::career_content::CareerData>>>,
}

const COMPETITIVE_OPTION_KEYS: &[&str] = &["rated", "ladder", "career", "careerPayout", "payout", "tournamentId"];

fn has_option_key(opts: &Value, key: &str) -> bool {
    opts.get(key).is_some_and(|v| !v.is_null() && *v != Value::Bool(false))
}

fn is_competitive_options(opts: &Value) -> bool {
    COMPETITIVE_OPTION_KEYS.iter().any(|k| has_option_key(opts, k))
}

fn strip_competitive_options(opts: &mut serde_json::Map<String, Value>) {
    for key in COMPETITIVE_OPTION_KEYS {
        opts.remove(*key);
    }
}

/// Returns true iff `user` is the sole human player seated at `table` (or the table owner if no human seat exists).
fn is_solo_owner_of_table(table: &TableEntry, user: &str) -> bool {
    let human_seats: Vec<&str> = table
        .seats
        .iter()
        .filter(|s| !s.player_type.to_ascii_lowercase().contains("computer"))
        .filter_map(|s| s.player_name.as_deref().filter(|n| !n.trim().is_empty()))
        .collect();
    if !human_seats.is_empty() {
        human_seats.iter().any(|n| n.eq_ignore_ascii_case(user))
            && human_seats.iter().all(|n| n.eq_ignore_ascii_case(user))
    } else {
        table.owner.eq_ignore_ascii_case(user)
    }
}

impl SoloManager {
    pub async fn open(
        db_path: Option<&Path>,
        packs_dir: PathBuf,
        sessions: Arc<SessionManager>,
        lobby: Arc<LobbyManager>,
        games: Arc<GameManager>,
        java_batches: bool,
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
        for s in SOLO_SCHEMA {
            sqlx::query(s).execute(&pool).await?;
        }
        Ok(Arc::new(Self {
            pool,
            sessions,
            lobby,
            games,
            packs_dir,
            java_batches,
            runtime: Arc::new(Mutex::new(SoloRuntime::default())),
            games_in_flight: Arc::new(AtomicUsize::new(0)),
            turns_pruned_at: AtomicI64::new(0),
            host_runtime: RwLock::new(None),
            reload_hooks: Mutex::new(Vec::new()),
            career_data: RwLock::new(None),
        }))
    }

    pub fn pool(&self) -> &SqlitePool {
        &self.pool
    }

    pub fn packs_dir(&self) -> &Path {
        &self.packs_dir
    }

    pub fn add_content_reload_hook(
        &self,
        hook: Arc<dyn Fn() -> Vec<crate::career_content::ContentPackReport> + Send + Sync>,
    ) {
        self.reload_hooks.lock().unwrap().push(hook);
    }

    pub fn set_host_runtime(&self, runtime: Arc<dyn HostRuntime>) {
        *self.host_runtime.write().unwrap() = Some(runtime);
    }

    pub async fn in_memory(
        sessions: Arc<SessionManager>,
        lobby: Arc<LobbyManager>,
        games: Arc<GameManager>,
    ) -> anyhow::Result<Arc<Self>> {
        Self::open(None, std::env::temp_dir().join("playmat-packs"), sessions, lobby, games, false).await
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
        sqlx::query("INSERT OR REPLACE INTO `solo_state` (`user`, `key`, `value`, `updatedAt`) VALUES (?, ?, ?, ?)")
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
        if self.java_batches
            && matches!(
                request.method.as_str(),
                "soloBatchSubmit"
                    | "soloBatchJobs"
                    | "soloBatchJob"
                    | "soloBatchCancel"
                    | "adminBatchJobs"
                    | "adminBatchCancel"
            )
        {
            // Java plays the AI games and owns their queue, scores and replays. Delegate the whole lifecycle.
            return Outcome::Declined;
        }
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

    /// Verifies that `user` owns the solo game `game_id` (either as the sole human player at its live table,
    /// or as the recorded owner in `solo_turns` if the table has already closed).
    async fn check_solo_game_access(&self, game_id: &str, user: &str) -> Result<Option<TableEntry>, Outcome> {
        if let Some(table) = self.lobby.table_for_game(game_id) {
            if is_solo_owner_of_table(&table, user) {
                return Ok(Some(table));
            }
            return Err(Outcome::error(NOT_AUTHORIZED, "That game belongs to another player."));
        }
        let owns_turns =
            sqlx::query_scalar::<_, i64>("SELECT 1 FROM `solo_turns` WHERE `gameId` = ? AND `user` = ? LIMIT 1")
                .bind(game_id)
                .bind(user)
                .fetch_optional(&self.pool)
                .await
                .ok()
                .flatten()
                .is_some();
        if owns_turns {
            Ok(None)
        } else {
            Err(Outcome::error(NOT_AUTHORIZED, "That solo game was not found for your account."))
        }
    }

    /// Persists a turn snapshot emitted by `hostGameTurn` into `solo_turns`.
    pub async fn record_turn(&self, game_id: &str, user: Option<&str>, turn: i64, active_player: &str, line: &Value) {
        if game_id.is_empty() {
            return;
        }
        let owner = user
            .filter(|s| !s.trim().is_empty())
            .map(str::to_string)
            .or_else(|| {
                self.lobby.table_for_game(game_id).and_then(|t| {
                    t.seats
                        .iter()
                        .find(|s| !s.player_type.to_lowercase().contains("computer"))
                        .and_then(|s| s.player_name.clone())
                        .or(Some(t.owner))
                })
            })
            .or_else(|| {
                line.get("start").and_then(|s| s.get("seats")).and_then(Value::as_array).and_then(|seats| {
                    seats.iter().find_map(|s| {
                        let is_human = s.get("human").and_then(Value::as_bool).unwrap_or_else(|| {
                            s.get("playerType")
                                .and_then(Value::as_str)
                                .is_some_and(|pt| !pt.to_ascii_lowercase().contains("computer"))
                        });
                        if is_human {
                            s.get("name").and_then(Value::as_str).filter(|n| !n.trim().is_empty()).map(str::to_string)
                        } else {
                            None
                        }
                    })
                })
            })
            .unwrap_or_default();
        let _ = sqlx::query(
            "INSERT OR REPLACE INTO `solo_turns` (`gameId`, `turn`, `user`, `activePlayer`, `line`, `createdAt`) \
             VALUES (?, ?, ?, ?, ?, ?)",
        )
        .bind(game_id)
        .bind(turn)
        .bind(&owner)
        .bind(active_player)
        .bind(line.to_string())
        .bind(now_ms())
        .execute(&self.pool)
        .await;
        let (now, last) = (now_ms(), self.turns_pruned_at.load(Ordering::Relaxed));
        if now - last >= PRUNE_EVERY_MS
            && self.turns_pruned_at.compare_exchange(last, now, Ordering::Relaxed, Ordering::Relaxed).is_ok()
        {
            self.prune_turns(now).await;
        }
    }

    /// Removes the turns of games past a player's newest `LINES_PER_USER`, or not played for `LINE_RETENTION_MS`
    /// (Java's `SoloStore.pruneLines`). A game being played keeps its turns.
    async fn prune_turns(&self, now: i64) {
        let old = sqlx::query_as::<_, (String, String)>(
            "SELECT `user`, `gameId` FROM (SELECT `user`, `gameId`, MAX(`createdAt`) AS `updated`, \
             ROW_NUMBER() OVER (PARTITION BY `user` ORDER BY MAX(`createdAt`) DESC) AS `n` \
             FROM `solo_turns` GROUP BY `user`, `gameId`) WHERE `updated` < ? OR `n` > ?",
        )
        .bind(now - LINE_RETENTION_MS)
        .bind(LINES_PER_USER)
        .fetch_all(&self.pool)
        .await;
        let old = match old {
            Ok(old) => old,
            Err(e) => return warn!("Solo: old turns couldn't be found: {e}"),
        };
        let running = self.lobby.running_game_ids();
        let mut removed = 0;
        for (user, game_id) in old.iter().filter(|(_, id)| !running.contains(id)) {
            let deleted = sqlx::query("DELETE FROM `solo_turns` WHERE `gameId` = ? AND `user` = ?")
                .bind(game_id)
                .bind(user)
                .execute(&self.pool)
                .await;
            match deleted {
                Ok(_) => {
                    self.games.forget_turns(game_id);
                    removed += 1;
                }
                Err(e) => warn!("Solo: game {game_id}'s old turns couldn't be removed: {e}"),
            }
        }
        if removed > 0 {
            info!("Solo: removed the turns of {removed} old games");
        }
    }

    /// A game carried on from a turn of another keeps the player's turns before it, so they can still be played again
    /// (Java's `SoloGames.seedResumedTurns`). Its host sends the turn it starts from.
    async fn carry_turns(&self, from_game: &str, to_game: &str, user: &str, prelude: Option<&Value>) {
        let Some(from_turn) = prelude.and_then(|p| p["turn"].as_i64()) else { return };
        let copied = sqlx::query(
            "INSERT OR IGNORE INTO `solo_turns` (`gameId`, `turn`, `user`, `activePlayer`, `line`, `createdAt`) \
             SELECT ?, `turn`, `user`, `activePlayer`, `line`, `createdAt` FROM `solo_turns` \
             WHERE `gameId` = ? AND `user` = ? AND `turn` < ?",
        )
        .bind(to_game)
        .bind(from_game)
        .bind(user)
        .bind(from_turn)
        .execute(&self.pool)
        .await;
        if let Err(e) = copied {
            warn!("Solo: earlier turns from game {from_game} couldn't be carried over: {e}");
            return;
        }
        let mut earlier = self.stored_turns(to_game, user).await;
        earlier.retain(|t| t["turn"].as_i64().is_some_and(|n| n < from_turn));
        self.games.carry_turns(to_game, earlier);
    }

    /// Loads recorded turns for `game_id`. Callers must verify ownership with `check_solo_game_access` first.
    async fn load_turns_for(&self, game_id: &str, user: &str) -> Vec<Value> {
        let mem = self.games.recorded_turns(game_id);
        if !mem.is_empty() {
            return mem;
        }
        self.stored_turns(game_id, user).await
    }

    async fn stored_turns(&self, game_id: &str, user: &str) -> Vec<Value> {
        let rows = sqlx::query(
            "SELECT `turn`, `activePlayer`, `line`, `createdAt` FROM `solo_turns` \
             WHERE `gameId` = ? AND `user` = ? ORDER BY `turn` ASC",
        )
        .bind(game_id)
        .bind(user)
        .fetch_all(&self.pool)
        .await
        .unwrap_or_default();
        rows.iter()
            .map(|r| {
                let raw_line: String = r.try_get(2).unwrap_or_else(|_| "null".into());
                let line: Value = serde_json::from_str(&raw_line).unwrap_or(Value::Null);
                json!({
                    "turn": r.try_get::<i64, _>(0).unwrap_or(1),
                    "activePlayerId": r.try_get::<String, _>(1).unwrap_or_default(),
                    "line": line,
                    "createdAt": r.try_get::<i64, _>(3).unwrap_or(0),
                })
            })
            .collect()
    }

    async fn save_game_snapshot(&self, user: &str, game_id: &str, table: Option<&TableEntry>) -> String {
        let turns = self.load_turns_for(game_id, user).await;
        let turn_num = turns.last().and_then(|t| t["turn"].as_i64()).unwrap_or(1);
        let latest_line = turns.last().and_then(|t| t.get("line")).cloned().unwrap_or(Value::Null);
        let table_name = table.map(|t| t.name.clone()).unwrap_or_else(|| format!("Solo Game (Turn {turn_num})"));
        let game_type = table.map(|t| t.game_type.clone()).unwrap_or_else(|| "Two Player Duel".into());
        let deck_type = table.map(|t| t.deck_type.clone()).unwrap_or_else(|| "Constructed - Freeform".into());
        let options = table.map(|t| t.options.clone()).unwrap_or_else(|| json!({}));
        let seats: Vec<Value> = match table {
            Some(t) => t
                .seats
                .iter()
                .map(|s| {
                    json!({
                        "name": s.player_name.as_deref().unwrap_or("Player"),
                        "playerType": s.player_type,
                        "skill": s.skill,
                        "deck": s.deck.clone().unwrap_or_else(|| json!({})),
                    })
                })
                .collect(),
            None => seats_from_line_json(&latest_line, user),
        };
        let save_id = uuid::Uuid::new_v4().to_string();
        let data = json!({
            "gameId": game_id,
            "tableName": table_name,
            "gameType": game_type,
            "deckType": deck_type,
            "options": options,
            "seats": seats,
            "turn": turn_num,
            "line": latest_line,
            "turns": turns,
        })
        .to_string();
        let _ = sqlx::query(
            "INSERT OR REPLACE INTO `solo_saves` (`id`, `user`, `name`, `format`, `turn`, `updatedAt`, `data`) \
             VALUES (?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&save_id)
        .bind(user)
        .bind(&table_name)
        .bind(&deck_type)
        .bind(turn_num)
        .bind(now_ms())
        .bind(&data)
        .execute(&self.pool)
        .await;
        save_id
    }

    fn leave_running_game(&self, user: &str, game_id: &str, reset_presence: bool) {
        self.sessions.push_to_user(
            user,
            json!({
                "method": "HOST_GAME_QUIT",
                "objectId": game_id,
                "data": Value::Null,
            }),
        );
        self.lobby.close_table_for_game(game_id, reset_presence);
        if reset_presence {
            self.sessions.set_user_playing(user, "Connected", "");
        }
    }

    async fn rpc_solo_resume(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let save_id = params.first().and_then(Value::as_str).unwrap_or("");
        let row = sqlx::query("SELECT `id`, `name`, `format`, `data` FROM `solo_saves` WHERE `id` = ? AND `user` = ?")
            .bind(save_id)
            .bind(user)
            .fetch_optional(&self.pool)
            .await
            .ok()
            .flatten();
        let Some(row) = row else {
            return Outcome::error(INVALID_PARAMS, "Saved game not found");
        };
        let saved_name: String = row.try_get(1).unwrap_or_else(|_| "Resumed Solo Game".into());
        let saved_format: String = row.try_get(2).unwrap_or_else(|_| "Constructed - Freeform".into());
        let raw_data: String = row.try_get(3).unwrap_or_else(|_| "{}".into());
        let data: Value = serde_json::from_str(&raw_data).unwrap_or_else(|_| json!({}));

        let table_name = data
            .get("tableName")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(&saved_name)
            .to_string();
        let game_type = data.get("gameType").and_then(Value::as_str).unwrap_or("Two Player Duel").to_string();
        let deck_type = data
            .get("deckType")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty() && *s != "Free Play")
            .unwrap_or(if saved_format == "Free Play" { "Constructed - Freeform" } else { &saved_format })
            .to_string();
        let prelude = data.get("line").filter(|v| v.is_object()).cloned().or_else(|| {
            data.get("turns")
                .and_then(Value::as_array)
                .and_then(|arr| arr.last())
                .and_then(|t| t.get("line"))
                .filter(|v| v.is_object())
                .cloned()
        });
        let mut options = data.get("options").filter(|v| v.is_object()).cloned().unwrap_or_else(|| json!({}));
        if let Some(obj) = options.as_object_mut() {
            strip_competitive_options(obj);
            obj.insert("lines".into(), json!(true));
            if let Some(p) = prelude.as_ref() {
                obj.insert("prelude".into(), p.clone());
            }
        }
        let seats = seats_from_saved_data(&data, prelude.as_ref(), user);
        match self.lobby.create_and_start_match(user, &table_name, &game_type, &deck_type, options, seats) {
            Ok((table_id, game_id)) => {
                let source = data["gameId"].as_str().unwrap_or("");
                self.carry_turns(source, &game_id, user, prelude.as_ref()).await;
                Outcome::Result(json!({"tableId": table_id, "gameId": game_id}))
            }
            Err(e) => Outcome::error(INVALID_PARAMS, e),
        }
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
        let table = match self.check_solo_game_access(game_id, user).await {
            Ok(Some(t)) => t,
            Ok(None) => return Outcome::error(INVALID_PARAMS, "That game is no longer running."),
            Err(e) => return e,
        };
        if is_competitive_options(&table.options) {
            return Outcome::error(INVALID_PARAMS, "Competitive or Career games cannot be saved and left.");
        }
        self.save_game_snapshot(user, game_id, Some(&table)).await;
        self.leave_running_game(user, game_id, true);
        Outcome::Result(Value::Bool(true))
    }

    async fn rpc_solo_fork(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let game_id = params.first().and_then(Value::as_str).unwrap_or("");
        if game_id.is_empty() {
            return Outcome::error(INVALID_PARAMS, "gameId is required");
        }
        let table = match self.check_solo_game_access(game_id, user).await {
            Ok(t) => t,
            Err(e) => return e,
        };
        if table.as_ref().is_some_and(|t| is_competitive_options(&t.options)) {
            return Outcome::error(INVALID_PARAMS, "Competitive or Career games cannot be forked.");
        }
        let turns = self.load_turns_for(game_id, user).await;
        let prelude = turns.last().and_then(|t| t.get("line")).filter(|v| v.is_object()).cloned();
        let table_name = table.as_ref().map(|t| t.name.clone()).unwrap_or_else(|| "Solo Fork".into());
        let game_type = table.as_ref().map(|t| t.game_type.clone()).unwrap_or_else(|| "Two Player Duel".into());
        let deck_type = table.as_ref().map(|t| t.deck_type.clone()).unwrap_or_else(|| "Constructed - Freeform".into());
        let mut options = table.as_ref().map(|t| t.options.clone()).unwrap_or_else(|| json!({}));
        if let Some(obj) = options.as_object_mut() {
            strip_competitive_options(obj);
            obj.insert("lines".into(), json!(true));
            if let Some(p) = prelude.as_ref() {
                obj.insert("prelude".into(), p.clone());
            }
        }
        let seats = seats_from_table_or_line(table.as_ref(), prelude.as_ref(), user);
        let (table_id, new_game_id) =
            match self.lobby.create_and_start_match(user, &table_name, &game_type, &deck_type, options, seats) {
                Ok(ids) => ids,
                Err(e) => return Outcome::error(INVALID_PARAMS, e),
            };
        self.carry_turns(game_id, &new_game_id, user, prelude.as_ref()).await;
        if table.is_some() {
            self.leave_running_game(user, game_id, false);
        }
        Outcome::Result(json!({"tableId": table_id, "gameId": new_game_id}))
    }

    async fn rpc_solo_turns(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let game_id = params.first().and_then(Value::as_str).unwrap_or("");
        if game_id.is_empty() {
            return Outcome::Result(Value::Array(Vec::new()));
        }
        let table = match self.check_solo_game_access(game_id, user).await {
            Ok(t) => t,
            Err(e) => return e,
        };
        if table.as_ref().is_some_and(|t| is_competitive_options(&t.options)) {
            return Outcome::error(NOT_AUTHORIZED, "Competitive or Career games cannot expose solo turn history.");
        }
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
            "SELECT `turn`, `activePlayer`, `createdAt` FROM `solo_turns` \
             WHERE `gameId` = ? AND `user` = ? ORDER BY `turn` ASC",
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
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let game_id = params.first().and_then(Value::as_str).unwrap_or("");
        if game_id.is_empty() {
            return Outcome::error(INVALID_PARAMS, "gameId is required");
        }
        let table = match self.check_solo_game_access(game_id, user).await {
            Ok(t) => t,
            Err(e) => return e,
        };
        if table.as_ref().is_some_and(|t| is_competitive_options(&t.options)) {
            return Outcome::error(NOT_AUTHORIZED, "Competitive or Career games cannot be branched.");
        }
        let wanted_turn = params.get(1).and_then(Value::as_i64);
        let turns = self.load_turns_for(game_id, user).await;
        let chosen = match wanted_turn {
            Some(t) => turns.iter().find(|entry| entry["turn"].as_i64() == Some(t)).or_else(|| turns.last()),
            None => turns.last(),
        };
        let prelude = chosen.and_then(|t| t.get("line")).filter(|v| v.is_object()).cloned();
        let turn_label = wanted_turn.or_else(|| chosen.and_then(|t| t["turn"].as_i64())).unwrap_or(1);
        let table_name = format!("What-If (Turn {turn_label})");
        let game_type = table.as_ref().map(|t| t.game_type.clone()).unwrap_or_else(|| "Two Player Duel".into());
        let deck_type = table.as_ref().map(|t| t.deck_type.clone()).unwrap_or_else(|| "Constructed - Freeform".into());
        let mut options = table.as_ref().map(|t| t.options.clone()).unwrap_or_else(|| json!({}));
        if let Some(obj) = options.as_object_mut() {
            strip_competitive_options(obj);
            obj.insert("lines".into(), json!(true));
            if let Some(p) = prelude.as_ref() {
                obj.insert("prelude".into(), p.clone());
            }
        }
        let seats = seats_from_table_or_line(table.as_ref(), prelude.as_ref(), user);
        let (table_id, new_game_id) =
            match self.lobby.create_and_start_match(user, &table_name, &game_type, &deck_type, options, seats) {
                Ok(ids) => ids,
                Err(e) => return Outcome::error(INVALID_PARAMS, e),
            };
        self.carry_turns(game_id, &new_game_id, user, prelude.as_ref()).await;
        if table.is_some() {
            self.save_game_snapshot(user, game_id, table.as_ref()).await;
            self.leave_running_game(user, game_id, false);
        }
        Outcome::Result(json!({"tableId": table_id, "gameId": new_game_id}))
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
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let game_id = params.first().and_then(Value::as_str).unwrap_or("").trim();
        if game_id.is_empty() {
            return Outcome::error(INVALID_PARAMS, "gameId is required");
        }
        let Some(table) = self.lobby.table_for_game(game_id) else {
            return Outcome::error(INVALID_PARAMS, "That game isn't running.");
        };
        if !is_solo_owner_of_table(&table, user) {
            return Outcome::error(NOT_AUTHORIZED, "Only the sole human player can export a solo game as a puzzle.");
        }
        if is_competitive_options(&table.options) || has_option_key(&table.options, "noPractice") {
            return Outcome::error(INVALID_PARAMS, "Competitive or no-practice games cannot be exported as puzzles.");
        }
        let name = params.get(2).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty());
        let text = params.get(3).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty());
        let objective = params.get(4).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty());
        let rt = self.host_runtime.read().unwrap().clone();
        let Some(rt) = rt else {
            return Outcome::error(INVALID_PARAMS, "That game isn't running.");
        };
        match rt.export_puzzle(game_id, user, name, text, objective) {
            Ok(exported) => Outcome::Result(exported),
            Err(reason) => Outcome::error(INVALID_PARAMS, reason),
        }
    }

    async fn batch_settings(&self) -> (usize, i64) {
        let concurrency =
            self.sessions.setting_value("batchConcurrency").await.and_then(|v| v.parse::<usize>().ok()).unwrap_or(2);
        let per_day =
            self.sessions.setting_value("batchGamesPerDay").await.and_then(|v| v.parse::<i64>().ok()).unwrap_or(20);
        (concurrency, per_day)
    }

    async fn rpc_batch_submit(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let Some(spec) = params.first().and_then(Value::as_object) else {
            return Outcome::error(INVALID_PARAMS, "spec object is required");
        };
        let (concurrency, per_day) = self.batch_settings().await;
        if concurrency == 0 {
            return Outcome::error(INVALID_PARAMS, "The server isn't playing batches right now.");
        }
        let game_type = spec
            .get("gameType")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("Two Player Duel")
            .to_string();
        if !matches!(
            game_type.as_str(),
            "Two Player Duel" | "Commander Two Player Duel" | "Freeform Commander Two Player Duel" | COMMANDER_POD
        ) {
            return Outcome::error(
                INVALID_PARAMS,
                "Batches play two-player duels, Commander duels, or Commander Free For All pods.",
            );
        }
        let extra_seats_arr = match spec.get("extraSeats") {
            None | Some(Value::Null) => Vec::new(),
            Some(Value::Array(arr)) => arr.clone(),
            Some(_) => return Outcome::error(INVALID_PARAMS, "extraSeats must be an array"),
        };
        if game_type == COMMANDER_POD {
            if extra_seats_arr.is_empty() || 2 + extra_seats_arr.len() > MAX_BATCH_SEATS {
                return Outcome::error(
                    INVALID_PARAMS,
                    "Commander Free For All batches need 1 to 4 extraSeats (3 to 6 players total).",
                );
            }
        } else if !extra_seats_arr.is_empty() {
            return Outcome::error(INVALID_PARAMS, "extraSeats is only supported for Commander Free For All batches.");
        }

        let total = spec.get("games").and_then(Value::as_i64).unwrap_or(10);
        if !(1..=MAX_BATCH_GAMES_PER_JOB).contains(&total) {
            return Outcome::error(INVALID_PARAMS, format!("games must be 1 to {MAX_BATCH_GAMES_PER_JOB}."));
        }
        let max_turns = spec.get("maxTurns").and_then(Value::as_i64).unwrap_or(30).clamp(1, MAX_BATCH_TURNS) as u32;
        let now = now_ms();
        let day_ago = now - 24 * 60 * 60 * 1000;
        let today: i64 = sqlx::query_scalar(
            "SELECT COALESCE(SUM(`total`), 0) FROM `solo_jobs` WHERE `user` = ? AND `createdAt` >= ? AND `status` != 'failed'",
        )
        .bind(user)
        .bind(day_ago)
        .fetch_one(&self.pool)
        .await
        .unwrap_or(0);
        if per_day > 0 && today + total > per_day {
            return Outcome::error(
                INVALID_PARAMS,
                format!(
                    "That's more batch games than one player may ask for in a day ({per_day}; {} left).",
                    (per_day - today).max(0)
                ),
            );
        }
        let open_jobs: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM `solo_jobs` WHERE `user` = ? AND `status` IN ('queued', 'running')",
        )
        .bind(user)
        .fetch_one(&self.pool)
        .await
        .unwrap_or(0);
        if open_jobs >= MAX_OPEN_BATCH_JOBS {
            return Outcome::error(
                INVALID_PARAMS,
                format!("You have {open_jobs} batches waiting already; let one finish first."),
            );
        }

        let Some(host_rt) = self.host_runtime.read().unwrap().clone() else {
            return Outcome::error(INTERNAL_ERROR, "Batch simulator is not configured on this server.");
        };

        let commander_format = game_type.to_ascii_lowercase().contains("commander");
        let name_a = spec
            .get("nameA")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("Deck A")
            .to_string();
        let name_b = spec
            .get("nameB")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("Deck B")
            .to_string();
        let skill_a = spec.get("skillA").and_then(Value::as_i64).unwrap_or(4).clamp(1, 10) as u32;
        let skill_b = spec.get("skillB").and_then(Value::as_i64).unwrap_or(4).clamp(1, 10) as u32;
        let ai_a = spec.get("aiA").and_then(Value::as_str).unwrap_or("COMPUTER_MAD").to_string();
        let ai_b = spec.get("aiB").and_then(Value::as_str).unwrap_or("COMPUTER_MAD").to_string();

        let build_seat = |idx: usize, name: String, deck_val: Option<&Value>, skill: u32, ai_type: String| -> SimSeat {
            let (mut deck, mut commanders, sideboard) = extract_sim_deck(deck_val, commander_format);
            if deck.is_empty() {
                let (fallback_deck, fallback_cmdrs) = default_batch_deck(idx, commander_format);
                deck = fallback_deck;
                if commanders.is_empty() {
                    commanders = fallback_cmdrs;
                }
            }
            SimSeat { name, deck, commanders, sideboard, skill, ai_type }
        };

        let mut sim_seats = Vec::with_capacity(2 + extra_seats_arr.len());
        sim_seats.push(build_seat(0, name_a.clone(), spec.get("deckA"), skill_a, ai_a));
        sim_seats.push(build_seat(1, name_b.clone(), spec.get("deckB"), skill_b, ai_b));
        for (offset, seat_val) in extra_seats_arr.iter().enumerate() {
            let idx = 2 + offset;
            let default_name = format!("Deck {}", seat_letter(idx));
            let sname = seat_val
                .get("name")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .unwrap_or(default_name);
            let sskill = seat_val.get("skill").and_then(Value::as_i64).unwrap_or(4).clamp(1, 10) as u32;
            let sai = seat_val.get("ai").and_then(Value::as_str).unwrap_or("COMPUTER_MAD").to_string();
            sim_seats.push(build_seat(idx, sname, seat_val.get("deck"), sskill, sai));
        }

        let kind = params
            .get(1)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("versus")
            .to_string();
        let seed =
            spec.get("seed").and_then(Value::as_i64).unwrap_or_else(|| (now_ms() as u64 & 0xFFFF_FFFF_FFFF) as i64);
        let job_id = uuid::Uuid::new_v4().to_string();
        let mut stored_spec = spec.clone();
        stored_spec.insert("nameA".into(), json!(name_a));
        stored_spec.insert("nameB".into(), json!(name_b));
        stored_spec.insert("skillA".into(), json!(skill_a));
        stored_spec.insert("skillB".into(), json!(skill_b));
        stored_spec.insert("gameType".into(), json!(game_type));
        stored_spec.insert("games".into(), json!(total));
        stored_spec.insert("seed".into(), json!(seed));
        stored_spec.insert("maxTurns".into(), json!(max_turns));
        let spec_str = Value::Object(stored_spec).to_string();

        let seat_count = sim_seats.len();
        let mut init_result = json!({
            "winsA": 0,
            "winsB": 0,
            "draws": 0,
            "errors": 0,
            "turns": 0,
            "aFirst": 0,
            "aFirstWins": 0,
            "mined": 0,
            "games": [],
            "closest": [],
        });
        if seat_count > 2 {
            init_result["winsBySeat"] = json!(vec![0i64; seat_count]);
        }
        let init_result_str = init_result.to_string();

        if let Err(e) = sqlx::query(
            "INSERT INTO `solo_jobs` (`id`, `user`, `kind`, `status`, `total`, `done`, `winsA`, `winsB`, `draws`, \
             `seed`, `spec`, `results`, `createdAt`, `updatedAt`) \
             VALUES (?, ?, ?, 'queued', ?, 0, 0, 0, 0, ?, ?, ?, ?, ?)",
        )
        .bind(&job_id)
        .bind(user)
        .bind(&kind)
        .bind(total)
        .bind(seed)
        .bind(&spec_str)
        .bind(&init_result_str)
        .bind(now)
        .bind(now)
        .execute(&self.pool)
        .await
        {
            return Outcome::error(INTERNAL_ERROR, format!("Could not store batch job: {e}"));
        }

        let cancel = Arc::new(AtomicBool::new(false));
        self.runtime.lock().unwrap().cancel_flags.insert(job_id.clone(), cancel.clone());
        spawn_batch_worker(
            self.pool.clone(),
            self.runtime.clone(),
            self.games_in_flight.clone(),
            host_rt,
            job_id.clone(),
            game_type.clone(),
            sim_seats.clone(),
            total as usize,
            seed,
            max_turns,
            concurrency.clamp(1, 8),
            cancel,
        );

        let seat_names = (seat_count > 2).then(|| sim_seats.iter().map(|s| s.name.clone()).collect::<Vec<_>>());
        let mut resp = json!({
            "id": job_id,
            "user": user,
            "kind": kind,
            "status": "queued",
            "created": now,
            "started": Value::Null,
            "finished": Value::Null,
            "games": total,
            "total": total,
            "done": 0,
            "nameA": name_a,
            "nameB": name_b,
            "gameType": game_type,
            "skillA": skill_a,
            "skillB": skill_b,
            "seed": seed,
            "maxTurns": max_turns,
            "winsA": 0,
            "winsB": 0,
            "draws": 0,
            "createdAt": now,
            "updatedAt": now,
            "result": init_result,
            "error": Value::Null,
        });
        if let Some(names) = seat_names {
            resp["seatNames"] = json!(names);
        }
        Outcome::Result(resp)
    }

    async fn rpc_batch_jobs(&self, caller: &Caller) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let rows = sqlx::query(
            "SELECT `id`, `user`, `kind`, `status`, `total`, `done`, `winsA`, `winsB`, `draws`, `seed`, \
             `createdAt`, `updatedAt`, `spec`, `results` \
             FROM `solo_jobs` WHERE `user` = ? ORDER BY `createdAt` DESC LIMIT 50",
        )
        .bind(user)
        .fetch_all(&self.pool)
        .await
        .unwrap_or_default();
        Outcome::Result(Value::Array(rows.iter().map(|r| job_row_json(r, false)).collect()))
    }

    async fn rpc_batch_job(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let job_id = params.first().and_then(Value::as_str).unwrap_or("");
        let row = sqlx::query(
            "SELECT `id`, `user`, `kind`, `status`, `total`, `done`, `winsA`, `winsB`, `draws`, `seed`, \
             `createdAt`, `updatedAt`, `spec`, `results` \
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
        Outcome::Result(job_row_json(&row, true))
    }

    async fn rpc_batch_cancel(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let job_id = params.first().and_then(Value::as_str).unwrap_or("");
        let changed = sqlx::query(
            "UPDATE `solo_jobs` SET `status` = 'cancelled', `updatedAt` = ? \
             WHERE `id` = ? AND `user` = ? AND `status` IN ('queued', 'running')",
        )
        .bind(now_ms())
        .bind(job_id)
        .bind(user)
        .execute(&self.pool)
        .await
        .map(|r| r.rows_affected() > 0)
        .unwrap_or(false);
        if changed {
            let rt = self.runtime.lock().unwrap();
            if let Some(flag) = rt.cancel_flags.get(job_id) {
                flag.store(true, Ordering::Relaxed);
            }
        }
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
            "SELECT `id`, `user`, `kind`, `status`, `total`, `done`, `winsA`, `winsB`, `draws`, `seed`, \
             `createdAt`, `updatedAt`, `spec`, `results` \
             FROM `solo_jobs` ORDER BY `createdAt` DESC LIMIT 100",
        )
        .fetch_all(&self.pool)
        .await
        .unwrap_or_default();
        let (concurrency, games_per_day) = self.batch_settings().await;
        let in_flight = self.games_in_flight.load(Ordering::Relaxed);
        Outcome::Result(json!({
            "concurrency": concurrency,
            "gamesPerDay": games_per_day,
            "gamesInFlight": in_flight,
            "jobs": rows.iter().map(|r| job_row_json(r, false)).collect::<Vec<_>>(),
        }))
    }

    async fn rpc_admin_batch_cancel(&self, caller: &Caller, params: &[Value]) -> Outcome {
        if let Err(o) = self.sessions.require_staff(caller, 2).await {
            return o;
        }
        let job_id = params.first().and_then(Value::as_str).unwrap_or("");
        let changed = sqlx::query(
            "UPDATE `solo_jobs` SET `status` = 'cancelled', `updatedAt` = ? \
             WHERE `id` = ? AND `status` IN ('queued', 'running')",
        )
        .bind(now_ms())
        .bind(job_id)
        .execute(&self.pool)
        .await
        .map(|r| r.rows_affected() > 0)
        .unwrap_or(false);
        if changed {
            let rt = self.runtime.lock().unwrap();
            if let Some(flag) = rt.cancel_flags.get(job_id) {
                flag.store(true, Ordering::Relaxed);
            }
        }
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
        let reports = self.run_content_reload_hooks().await;
        if let Some(rep) = reports.into_iter().find(|r| r.id == id) {
            return Outcome::Result(json!({
                "id": rep.id,
                "name": rep.name,
                "version": rep.version,
                "loaded": rep.loaded,
                "problems": rep.problems,
                "uploadedAt": now,
            }));
        }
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
        let _ = self.run_content_reload_hooks().await;
        Outcome::Result(Value::Array(self.list_packs().await))
    }

    async fn rpc_admin_content_pack_reload(&self, caller: &Caller) -> Outcome {
        if let Err(o) = self.sessions.require_staff(caller, 2).await {
            return o;
        }
        let _ = self.run_content_reload_hooks().await;
        Outcome::Result(Value::Array(self.list_packs().await))
    }

    async fn run_content_reload_hooks(&self) -> Vec<crate::career_content::ContentPackReport> {
        *self.career_data.write().unwrap() = None;
        let hooks = self.reload_hooks.lock().unwrap().clone();
        let mut merged: Vec<crate::career_content::ContentPackReport> = Vec::new();
        for hook in hooks {
            for rep in hook() {
                if let Some(slot) = merged.iter_mut().find(|r| r.id == rep.id) {
                    *slot = rep;
                } else {
                    merged.push(rep);
                }
            }
        }
        let now = now_ms();
        for rep in &merged {
            let probs = json!(rep.problems).to_string();
            let updated = sqlx::query(
                "UPDATE `content_packs` SET `name` = ?, `version` = ?, `loaded` = ?, `problems` = ? WHERE `id` = ?",
            )
            .bind(&rep.name)
            .bind(&rep.version)
            .bind(i64::from(rep.loaded))
            .bind(&probs)
            .bind(&rep.id)
            .execute(&self.pool)
            .await
            .map(|r| r.rows_affected() > 0)
            .unwrap_or(false);
            if !updated {
                let _ = sqlx::query(
                    "INSERT OR REPLACE INTO `content_packs` (`id`, `name`, `version`, `loaded`, `problems`, `uploadedAt`) \
                     VALUES (?, ?, ?, ?, ?, ?)",
                )
                .bind(&rep.id)
                .bind(&rep.name)
                .bind(&rep.version)
                .bind(i64::from(rep.loaded))
                .bind(&probs)
                .bind(now)
                .execute(&self.pool)
                .await;
            }
        }
        merged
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
        let data = {
            let cached = self.career_data.read().unwrap().clone();
            match cached {
                Some(d) => d,
                None => {
                    let loaded = Arc::new(crate::career_content::CareerData::load_default(Some(&self.packs_dir)));
                    *self.career_data.write().unwrap() = Some(loaded.clone());
                    loaded
                }
            }
        };
        if let Some(deck) = data.resolve_deck(file) {
            return Outcome::Result(deck);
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
        let name =
            params.first().and_then(Value::as_str).filter(|s| !s.trim().is_empty()).unwrap_or("Ghost Deck").to_string();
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
        let row =
            sqlx::query("SELECT `code`, `owner`, `name`, `deck`, `wins`, `losses` FROM `solo_ghosts` WHERE `code` = ?")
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
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let tid = params.first().and_then(Value::as_str).unwrap_or("").to_string();
        if tid.is_empty() {
            return Outcome::error(INVALID_PARAMS, "tableId is required");
        }
        let Some(table) = self.lobby.table_by_id(&tid) else {
            return Outcome::error(INVALID_PARAMS, "Table not found");
        };
        if !is_solo_owner_of_table(&table, user) {
            return Outcome::error(NOT_AUTHORIZED, "That table belongs to another player.");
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
        let row =
            sqlx::query("SELECT `rating`, `games`, `skill` FROM `solo_adaptive` WHERE `user` = ? AND `format` = ?")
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
        let _ = sqlx::query("UPDATE `solo_inbox` SET `seen` = 1 WHERE `user` = ?").bind(user).execute(&self.pool).await;
        Outcome::Result(Value::Bool(true))
    }
}

fn default_solo_deck(basic: &str, creature: &str, spell: &str) -> Value {
    json!({
        "name": "Solo Deck",
        "cards": [
            {"cardName": basic, "amount": 24},
            {"cardName": creature, "amount": 20},
            {"cardName": spell, "amount": 16},
        ],
        "sideboard": [],
    })
}

fn default_solo_seats(user: &str) -> Vec<SeatLaunch> {
    vec![
        SeatLaunch {
            name: user.to_string(),
            player_type: "HUMAN".into(),
            skill: 6,
            deck: default_solo_deck("Mountain", "Raging Goblin", "Lightning Bolt"),
        },
        SeatLaunch {
            name: "Computer".into(),
            player_type: "COMPUTER_MAD".into(),
            skill: 5,
            deck: default_solo_deck("Forest", "Grizzly Bears", "Giant Growth"),
        },
    ]
}

fn seats_from_line_json(line: &Value, user: &str) -> Vec<Value> {
    if let Some(arr) = line.get("start").and_then(|s| s.get("seats")).and_then(Value::as_array) {
        if arr.len() >= 2 {
            return arr
                .iter()
                .map(|s| {
                    let human = s["human"].as_bool().unwrap_or(false);
                    let deck_cards = s["deck"].as_array().cloned().unwrap_or_default();
                    let side_cards = s["sideboard"].as_array().cloned().unwrap_or_default();
                    let cmdrs = s["commanders"].as_array().cloned().unwrap_or_default();
                    let mut deck = json!({"cards": deck_cards, "sideboard": side_cards});
                    if !cmdrs.is_empty() {
                        deck["commanders"] = Value::Array(cmdrs);
                    }
                    json!({
                        "name": s["name"].as_str().unwrap_or(if human { user } else { "Computer" }),
                        "playerType": if human { "HUMAN" } else { "COMPUTER_MAD" },
                        "skill": 5,
                        "deck": deck,
                    })
                })
                .collect();
        }
    }
    default_solo_seats(user)
        .into_iter()
        .map(|s| json!({"name": s.name, "playerType": s.player_type, "skill": s.skill, "deck": s.deck}))
        .collect()
}

fn seats_from_saved_data(data: &Value, prelude: Option<&Value>, user: &str) -> Vec<SeatLaunch> {
    if let Some(arr) = data.get("seats").and_then(Value::as_array) {
        if arr.len() >= 2 {
            return arr
                .iter()
                .map(|s| SeatLaunch {
                    name: s["name"].as_str().unwrap_or("Player").to_string(),
                    player_type: s["playerType"].as_str().unwrap_or("HUMAN").to_string(),
                    skill: s["skill"].as_i64().unwrap_or(5),
                    deck: s["deck"].clone(),
                })
                .collect();
        }
    }
    if let Some(line) = prelude {
        let from_line = seats_from_line_json(line, user);
        if from_line.len() >= 2 {
            return from_line
                .into_iter()
                .map(|s| SeatLaunch {
                    name: s["name"].as_str().unwrap_or("Player").to_string(),
                    player_type: s["playerType"].as_str().unwrap_or("HUMAN").to_string(),
                    skill: s["skill"].as_i64().unwrap_or(5),
                    deck: s["deck"].clone(),
                })
                .collect();
        }
    }
    default_solo_seats(user)
}

fn seats_from_table_or_line(table: Option<&TableEntry>, prelude: Option<&Value>, user: &str) -> Vec<SeatLaunch> {
    if let Some(t) = table {
        if t.seats.len() >= 2 {
            return t
                .seats
                .iter()
                .map(|s| SeatLaunch {
                    name: s.player_name.clone().unwrap_or_else(|| "Player".into()),
                    player_type: s.player_type.clone(),
                    skill: s.skill,
                    deck: s.deck.clone().unwrap_or_else(|| json!({})),
                })
                .collect();
        }
    }
    if let Some(line) = prelude {
        let from_line = seats_from_line_json(line, user);
        if from_line.len() >= 2 {
            return from_line
                .into_iter()
                .map(|s| SeatLaunch {
                    name: s["name"].as_str().unwrap_or("Player").to_string(),
                    player_type: s["playerType"].as_str().unwrap_or("HUMAN").to_string(),
                    skill: s["skill"].as_i64().unwrap_or(5),
                    deck: s["deck"].clone(),
                })
                .collect();
        }
    }
    default_solo_seats(user)
}

fn game_record_margin(rec: &Value) -> i64 {
    let winner = rec.get("winner").and_then(Value::as_str).unwrap_or("");
    if winner == "draw" {
        return 0;
    }
    if winner.is_empty() || winner == "error" {
        return i64::MAX;
    }
    if let Some(by_seat) = rec.get("lifeBySeat").and_then(Value::as_array) {
        let winning_seat = (winner.as_bytes()[0].wrapping_sub(b'A')) as usize;
        if by_seat.len() < 2 || winning_seat >= by_seat.len() {
            return i64::MAX;
        }
        let win_life = by_seat[winning_seat].as_i64().unwrap_or(0);
        let best_opp = by_seat
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != winning_seat)
            .filter_map(|(_, v)| v.as_i64())
            .max()
            .unwrap_or(0);
        return (win_life - best_opp).abs();
    }
    let a = rec.get("lifeA").and_then(Value::as_i64).unwrap_or(0);
    let b = rec.get("lifeB").and_then(Value::as_i64).unwrap_or(0);
    (a - b).abs()
}

#[allow(clippy::too_many_arguments)]
fn spawn_batch_worker(
    pool: SqlitePool,
    runtime: Arc<Mutex<SoloRuntime>>,
    games_in_flight: Arc<AtomicUsize>,
    host_rt: Arc<dyn HostRuntime>,
    job_id: String,
    game_type: String,
    seats: Vec<SimSeat>,
    total: usize,
    base_seed: i64,
    max_turns: u32,
    concurrency: usize,
    cancel: Arc<AtomicBool>,
) {
    tokio::spawn(async move {
        let seat_count = seats.len();
        let started = now_ms();
        let _ = sqlx::query(
            "UPDATE `solo_jobs` SET `status` = 'running', `updatedAt` = ? WHERE `id` = ? AND `status` = 'queued'",
        )
        .bind(started)
        .bind(&job_id)
        .execute(&pool)
        .await;

        let sem = Arc::new(tokio::sync::Semaphore::new(concurrency.max(1)));
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<(usize, i64, SimGameResult)>();
        let producer_cancel = cancel.clone();
        let producer_in_flight = games_in_flight.clone();
        tokio::spawn(async move {
            for n in 0..total {
                if producer_cancel.load(Ordering::Relaxed) {
                    break;
                }
                let Ok(permit) = sem.clone().acquire_owned().await else {
                    break;
                };
                if producer_cancel.load(Ordering::Relaxed) {
                    drop(permit);
                    break;
                }
                let game_seed = base_seed.wrapping_add(n as i64);
                let req =
                    SimGameRequest { game_type: game_type.clone(), seats: seats.clone(), seed: game_seed, max_turns };
                let rt_clone = host_rt.clone();
                let cancel_clone = producer_cancel.clone();
                let in_flight_clone = producer_in_flight.clone();
                let tx_clone = tx.clone();
                tokio::spawn(async move {
                    in_flight_clone.fetch_add(1, Ordering::Relaxed);
                    let res = tokio::task::spawn_blocking(move || rt_clone.simulate_game(req, cancel_clone))
                        .await
                        .unwrap_or_else(|e| SimGameResult {
                            winner: None,
                            first: 0,
                            turns: 0,
                            life_by_seat: vec![0; seat_count],
                            error: Some(format!("worker panicked: {e}")),
                        });
                    in_flight_clone.fetch_sub(1, Ordering::Relaxed);
                    drop(permit);
                    let _ = tx_clone.send((n, game_seed, res));
                });
            }
        });

        let mut done: i64 = 0;
        let mut wins_a: i64 = 0;
        let mut wins_b: i64 = 0;
        let mut wins_by_seat: Option<Vec<i64>> = (seat_count > 2).then(|| vec![0; seat_count]);
        let mut draws: i64 = 0;
        let mut errors: i64 = 0;
        let mut turns_sum: i64 = 0;
        let mut a_first: i64 = 0;
        let mut a_first_wins: i64 = 0;
        let mut games_out: Vec<Value> = Vec::with_capacity(total);
        let mut last_error: Option<String> = None;

        while let Some((n, game_seed, res)) = rx.recv().await {
            if cancel.load(Ordering::Relaxed) && res.error.as_deref() == Some("cancelled") {
                continue;
            }
            done += 1;
            let first_letter = seat_letter(res.first);
            let winner_str = if let Some(err) = &res.error {
                errors += 1;
                last_error = Some(err.clone());
                "error".to_string()
            } else if let Some(w) = res.winner {
                if w < seat_count {
                    if let Some(by) = wins_by_seat.as_mut() {
                        by[w] += 1;
                    }
                    if w == 0 {
                        wins_a += 1;
                    } else if w == 1 {
                        wins_b += 1;
                    }
                    turns_sum += res.turns as i64;
                    if res.first == 0 {
                        a_first += 1;
                        if w == 0 {
                            a_first_wins += 1;
                        }
                    }
                    seat_letter(w)
                } else {
                    errors += 1;
                    "error".to_string()
                }
            } else {
                draws += 1;
                turns_sum += res.turns as i64;
                if res.first == 0 {
                    a_first += 1;
                }
                "draw".to_string()
            };

            let life_a = res.life_by_seat.first().copied().unwrap_or(0);
            let life_b = res.life_by_seat.get(1).copied().unwrap_or(0);
            let mut rec = json!({
                "n": n,
                "seed": game_seed,
                "winner": winner_str,
                "turns": res.turns,
                "first": first_letter,
                "lifeA": life_a,
                "lifeB": life_b,
                "mined": 0,
            });
            if seat_count > 2 {
                rec["lifeBySeat"] = json!(res.life_by_seat);
            }
            games_out.push(rec);
            games_out.sort_by_key(|g| g["n"].as_u64().unwrap_or(0));

            let mut closest: Vec<Value> =
                games_out.iter().filter(|g| g["winner"].as_str().is_some_and(|w| w != "error")).cloned().collect();
            closest.sort_by_key(game_record_margin);
            closest.truncate(MAX_KEPT_CLOSEST);

            let mut res_obj = json!({
                "winsA": wins_a,
                "winsB": wins_b,
                "draws": draws,
                "errors": errors,
                "turns": turns_sum,
                "aFirst": a_first,
                "aFirstWins": a_first_wins,
                "mined": 0,
                "started": started,
                "finished": Value::Null,
                "error": &last_error,
                "games": &games_out,
                "closest": &closest,
            });
            if let Some(by) = &wins_by_seat {
                res_obj["winsBySeat"] = json!(by);
            }
            let _ = sqlx::query(
                "UPDATE `solo_jobs` SET `done` = ?, `winsA` = ?, `winsB` = ?, `draws` = ?, \
                 `results` = ?, `updatedAt` = ? WHERE `id` = ?",
            )
            .bind(done)
            .bind(wins_a)
            .bind(wins_b)
            .bind(draws)
            .bind(res_obj.to_string())
            .bind(now_ms())
            .bind(&job_id)
            .execute(&pool)
            .await;
        }

        let finished = now_ms();
        let final_status = if cancel.load(Ordering::Relaxed) {
            "cancelled"
        } else if done > 0 && errors == done {
            "failed"
        } else {
            "done"
        };
        let mut closest: Vec<Value> =
            games_out.iter().filter(|g| g["winner"].as_str().is_some_and(|w| w != "error")).cloned().collect();
        closest.sort_by_key(game_record_margin);
        closest.truncate(MAX_KEPT_CLOSEST);
        let mut final_res = json!({
            "winsA": wins_a,
            "winsB": wins_b,
            "draws": draws,
            "errors": errors,
            "turns": turns_sum,
            "aFirst": a_first,
            "aFirstWins": a_first_wins,
            "mined": 0,
            "started": started,
            "finished": finished,
            "error": last_error,
            "games": games_out,
            "closest": closest,
        });
        if let Some(by) = &wins_by_seat {
            final_res["winsBySeat"] = json!(by);
        }
        let _ = sqlx::query(
            "UPDATE `solo_jobs` SET `status` = ?, `done` = ?, `winsA` = ?, `winsB` = ?, `draws` = ?, \
             `results` = ?, `updatedAt` = ? WHERE `id` = ?",
        )
        .bind(final_status)
        .bind(done)
        .bind(wins_a)
        .bind(wins_b)
        .bind(draws)
        .bind(final_res.to_string())
        .bind(finished)
        .bind(&job_id)
        .execute(&pool)
        .await;

        runtime.lock().unwrap().cancel_flags.remove(&job_id);
    });
}

fn job_row_json(r: &sqlx::sqlite::SqliteRow, with_games: bool) -> Value {
    let id: String = r.try_get(0).unwrap_or_default();
    let user: String = r.try_get(1).unwrap_or_default();
    let kind: String = r.try_get(2).unwrap_or_default();
    let status: String = r.try_get(3).unwrap_or_default();
    let total: i64 = r.try_get(4).unwrap_or(0);
    let done: i64 = r.try_get(5).unwrap_or(0);
    let wins_a: i64 = r.try_get(6).unwrap_or(0);
    let wins_b: i64 = r.try_get(7).unwrap_or(0);
    let draws: i64 = r.try_get(8).unwrap_or(0);
    let seed: i64 = r.try_get(9).unwrap_or(0);
    let created_at: i64 = r.try_get(10).unwrap_or(0);
    let updated_at: i64 = r.try_get(11).unwrap_or(0);
    let spec_raw: String = r.try_get(12).unwrap_or_else(|_| "{}".into());
    let results_raw: String = r.try_get(13).unwrap_or_else(|_| "{}".into());
    let spec: Value = serde_json::from_str(&spec_raw).unwrap_or_else(|_| json!({}));
    let parsed_res: Value = serde_json::from_str(&results_raw).unwrap_or_else(|_| json!({}));

    let name_a = spec.get("nameA").and_then(Value::as_str).unwrap_or("Deck A");
    let name_b = spec.get("nameB").and_then(Value::as_str).unwrap_or("Deck B");
    let game_type = spec.get("gameType").and_then(Value::as_str).unwrap_or("Two Player Duel");
    let skill_a = spec.get("skillA").and_then(Value::as_i64).unwrap_or(4);
    let skill_b = spec.get("skillB").and_then(Value::as_i64).unwrap_or(4);
    let max_turns = spec.get("maxTurns").and_then(Value::as_i64).unwrap_or(30);
    let seat_names = spec.get("extraSeats").and_then(Value::as_array).filter(|a| !a.is_empty()).map(|extras| {
        let mut names = vec![name_a.to_string(), name_b.to_string()];
        for (i, s) in extras.iter().enumerate() {
            let fallback = format!("Deck {}", seat_letter(2 + i));
            names.push(s.get("name").and_then(Value::as_str).unwrap_or(&fallback).to_string());
        }
        names
    });

    let (started, finished, error, mut result_obj) = if let Some(obj) = parsed_res.as_object() {
        let started = obj.get("started").cloned().unwrap_or(Value::Null);
        let finished = obj.get("finished").cloned().unwrap_or(Value::Null);
        let error = obj.get("error").cloned().unwrap_or(Value::Null);
        let mut out = obj.clone();
        out.remove("started");
        out.remove("finished");
        out.remove("error");
        if !with_games {
            out.insert("games".into(), json!([]));
        }
        (started, finished, error, Value::Object(out))
    } else {
        let games = if with_games { parsed_res } else { json!([]) };
        (
            Value::Null,
            Value::Null,
            Value::Null,
            json!({
                "winsA": wins_a,
                "winsB": wins_b,
                "draws": draws,
                "errors": 0,
                "turns": 0,
                "aFirst": 0,
                "aFirstWins": 0,
                "mined": 0,
                "games": games,
                "closest": [],
            }),
        )
    };
    if result_obj.get("winsA").is_none() {
        result_obj["winsA"] = json!(wins_a);
    }
    if result_obj.get("winsB").is_none() {
        result_obj["winsB"] = json!(wins_b);
    }
    if result_obj.get("draws").is_none() {
        result_obj["draws"] = json!(draws);
    }

    let mut obj = json!({
        "id": id,
        "user": user,
        "kind": kind,
        "status": status,
        "created": created_at,
        "started": started,
        "finished": finished,
        "games": total,
        "total": total,
        "done": done,
        "nameA": name_a,
        "nameB": name_b,
        "gameType": game_type,
        "skillA": skill_a,
        "skillB": skill_b,
        "seed": seed,
        "maxTurns": max_turns,
        "winsA": wins_a,
        "winsB": wins_b,
        "draws": draws,
        "createdAt": created_at,
        "updatedAt": updated_at,
        "result": result_obj,
        "error": error,
    });
    if let Some(names) = seat_names {
        obj["seatNames"] = json!(names);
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

    struct MockHostRuntime {
        delay_ms: u64,
    }

    impl HostRuntime for MockHostRuntime {
        fn simulate_game(&self, req: SimGameRequest, cancelled: Arc<AtomicBool>) -> SimGameResult {
            if self.delay_ms > 0 {
                for _ in 0..10 {
                    if cancelled.load(Ordering::Relaxed) {
                        return SimGameResult {
                            winner: None,
                            first: 0,
                            turns: 0,
                            life_by_seat: vec![0; req.seats.len()],
                            error: Some("cancelled".into()),
                        };
                    }
                    std::thread::sleep(Duration::from_millis(self.delay_ms / 10));
                }
            }
            if cancelled.load(Ordering::Relaxed) {
                return SimGameResult {
                    winner: None,
                    first: 0,
                    turns: 0,
                    life_by_seat: vec![0; req.seats.len()],
                    error: Some("cancelled".into()),
                };
            }
            let n = req.seats.len();
            let winner = (req.seed.unsigned_abs() as usize) % n;
            let mut life = vec![0i32; n];
            life[winner] = 12;
            SimGameResult {
                winner: Some(winner),
                first: (req.seed.unsigned_abs() as usize) % n,
                turns: 7,
                life_by_seat: life,
                error: None,
            }
        }

        fn export_puzzle(
            &self,
            game_id: &str,
            _user: &str,
            name: Option<&str>,
            text: Option<&str>,
            objective: Option<&str>,
        ) -> Result<Value, String> {
            if game_id == "missing" {
                return Err("That game isn't running.".into());
            }
            Ok(json!({
                "puzzle": {
                    "id": "p-0123456789ab",
                    "name": name.unwrap_or("Puzzle"),
                    "text": text.unwrap_or("Your opponent is at 4 life. Win this turn."),
                    "objective": objective.unwrap_or("win"),
                    "you": {"life": 17, "hand": ["Lightning Bolt"], "battlefield": ["Mountain"], "graveyard": [], "library": []},
                    "opponent": {"life": 4, "hand": [], "battlefield": ["Grizzly Bears|tapped"], "graveyard": [], "library": []},
                },
                "left": [],
            }))
        }
    }

    #[tokio::test]
    async fn solo_ghosts_batches_saves_and_adaptive() {
        let sessions = SessionManager::in_memory(ServerConfig::default()).await.unwrap();
        let lobby = LobbyManager::in_memory(sessions.clone(), EventManager::new()).await.unwrap();
        let games = GameManager::new(std::env::temp_dir(), sessions.clone(), lobby.clone());
        let solo = SoloManager::in_memory(sessions, lobby.clone(), games).await.unwrap();
        solo.set_host_runtime(Arc::new(MockHostRuntime { delay_ms: 0 }));
        let alice = Caller { user: Some("Alice".into()), connection: 1, ..Caller::default() };

        // Ghost share -> fetch -> unshare
        let Outcome::Result(g) =
            solo.call(&alice, &req("ghostShare", vec![json!("Mono Red"), json!({"cards": []})])).await
        else {
            panic!("expected ghost");
        };
        let code = g["code"].as_str().unwrap().to_string();
        let Outcome::Result(opp) = solo.call(&alice, &req("ghostDeck", vec![json!(code)])).await else {
            panic!("expected ghost opponent");
        };
        assert_eq!(opp["name"], json!("Mono Red"));
        assert_eq!(solo.call(&alice, &req("ghostUnshare", vec![json!(code)])).await, Outcome::Result(json!(true)));

        // 2-player batch submit -> streams to done -> fetch full game records
        let Outcome::Result(job) =
            solo.call(&alice, &req("soloBatchSubmit", vec![json!({"games": 4, "seed": 42})])).await
        else {
            panic!("expected batch job");
        };
        let jid = job["id"].as_str().unwrap().to_string();
        let mut fetched = Value::Null;
        for _ in 0..50 {
            let Outcome::Result(v) = solo.call(&alice, &req("soloBatchJob", vec![json!(jid)])).await else {
                panic!("expected job");
            };
            fetched = v;
            if fetched["status"] == json!("done") {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert_eq!(fetched["status"], json!("done"));
        assert_eq!(fetched["total"], json!(4));
        assert_eq!(fetched["done"], json!(4));
        assert_eq!(fetched["result"]["games"].as_array().unwrap().len(), 4);

        // 4-player Commander Free For All pod batch
        let Outcome::Result(pod_job) = solo
            .call(
                &alice,
                &req(
                    "soloBatchSubmit",
                    vec![json!({
                        "games": 4,
                        "seed": 100,
                        "gameType": "Commander Free For All",
                        "nameA": "Krenko",
                        "nameB": "Talrand",
                        "extraSeats": [
                            {"name": "Meren", "skill": 4},
                            {"name": "Ghalta", "skill": 4}
                        ]
                    })],
                ),
            )
            .await
        else {
            panic!("expected commander pod batch job");
        };
        assert_eq!(pod_job["gameType"], json!("Commander Free For All"));
        assert_eq!(pod_job["seatNames"], json!(["Krenko", "Talrand", "Meren", "Ghalta"]));
        let pod_id = pod_job["id"].as_str().unwrap().to_string();
        let mut pod_fetched = Value::Null;
        for _ in 0..50 {
            let Outcome::Result(v) = solo.call(&alice, &req("soloBatchJob", vec![json!(pod_id)])).await else {
                panic!("expected pod job");
            };
            pod_fetched = v;
            if pod_fetched["status"] == json!("done") {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert_eq!(pod_fetched["status"], json!("done"));
        assert_eq!(pod_fetched["result"]["winsBySeat"], json!([1, 1, 1, 1]));

        // Live puzzle export requires a non-competitive solo table owned by the caller
        let (_, solo_gid) = lobby
            .create_and_start_match(
                "Alice",
                "Solo Export Test",
                "Two Player Duel",
                "Constructed - Freeform",
                json!({"lines": true}),
                default_solo_seats("Alice"),
            )
            .unwrap();
        let Outcome::Result(exported) =
            solo.call(&alice, &req("gamePuzzleExport", vec![json!(solo_gid), json!("s1"), json!("Bolt Lethal")])).await
        else {
            panic!("expected puzzle export");
        };
        assert_eq!(exported["puzzle"]["name"], json!("Bolt Lethal"));
        assert_eq!(exported["puzzle"]["you"]["life"], json!(17));
        assert_eq!(exported["puzzle"]["opponent"]["life"], json!(4));
        assert_eq!(
            solo.call(&alice, &req("gamePuzzleExport", vec![json!("missing"), json!("s1")])).await,
            Outcome::error(INVALID_PARAMS, "That game isn't running.")
        );

        // Adaptive skill view
        let Outcome::Result(ad) = solo.call(&alice, &req("soloAdaptive", vec![json!("standard")])).await else {
            panic!("expected adaptive");
        };
        assert_eq!(ad["skill"], json!(5));
    }

    #[tokio::test]
    async fn solo_batch_cancel_stops_running_batch() {
        let sessions = SessionManager::in_memory(ServerConfig::default()).await.unwrap();
        let lobby = LobbyManager::in_memory(sessions.clone(), EventManager::new()).await.unwrap();
        let games = GameManager::new(std::env::temp_dir(), sessions.clone(), lobby.clone());
        let solo = SoloManager::in_memory(sessions, lobby.clone(), games).await.unwrap();
        solo.set_host_runtime(Arc::new(MockHostRuntime { delay_ms: 200 }));
        let alice = Caller { user: Some("Alice".into()), connection: 1, ..Caller::default() };

        let Outcome::Result(job) =
            solo.call(&alice, &req("soloBatchSubmit", vec![json!({"games": 10, "seed": 7})])).await
        else {
            panic!("expected batch job");
        };
        let jid = job["id"].as_str().unwrap().to_string();
        assert_eq!(solo.call(&alice, &req("soloBatchCancel", vec![json!(jid)])).await, Outcome::Result(json!(true)));
        let Outcome::Result(after) = solo.call(&alice, &req("soloBatchJob", vec![json!(jid)])).await else {
            panic!("expected job");
        };
        assert_eq!(after["status"], json!("cancelled"));
    }

    #[tokio::test]
    async fn batch_job_lifecycle_stays_on_java_when_available() {
        let sessions = SessionManager::in_memory(ServerConfig::default()).await.unwrap();
        let lobby = LobbyManager::in_memory(sessions.clone(), EventManager::new()).await.unwrap();
        let games = GameManager::new(std::env::temp_dir(), sessions.clone(), lobby.clone());
        let solo = SoloManager::open(None, std::env::temp_dir().join("playmat-packs"), sessions, lobby, games, true)
            .await
            .unwrap();
        let alice = Caller { user: Some("Alice".into()), connection: 1, ..Caller::default() };
        for (method, params) in [
            ("soloBatchSubmit", vec![json!({"gameType": "Commander Free For All", "extraSeats": [{}]})]),
            ("soloBatchJobs", vec![]),
            ("soloBatchJob", vec![json!("pod")]),
            ("soloBatchCancel", vec![json!("pod")]),
            ("adminBatchJobs", vec![]),
            ("adminBatchCancel", vec![json!("pod")]),
        ] {
            assert_eq!(solo.call(&alice, &req(method, params)).await, Outcome::Declined, "{method}");
        }
    }

    #[tokio::test]
    async fn old_games_turns_are_removed() {
        let sessions = SessionManager::in_memory(ServerConfig::default()).await.unwrap();
        let lobby = LobbyManager::in_memory(sessions.clone(), EventManager::new()).await.unwrap();
        let games = GameManager::new(std::env::temp_dir(), sessions.clone(), lobby.clone());
        let solo = SoloManager::in_memory(sessions.clone(), lobby.clone(), games.clone()).await.unwrap();
        let (now, day) = (now_ms(), 24 * 60 * 60 * 1000);
        // a game of two turns, the last one played this many days ago
        let played = |gid: String, user: &'static str, days: i64| {
            let (solo, games) = (solo.clone(), games.clone());
            async move {
                for (turn, at) in [(1, now - days * day - 60_000), (2, now - days * day)] {
                    let line = json!({"turn": turn});
                    let params = vec![json!(gid), json!(""), json!(turn), json!(""), line.clone()];
                    games.call(&Caller::default(), &req("hostGameTurn", params)).await;
                    sqlx::query("INSERT INTO `solo_turns` VALUES (?, ?, ?, '', ?, ?)")
                        .bind(&gid)
                        .bind(turn)
                        .bind(user)
                        .bind(line.to_string())
                        .bind(at)
                        .execute(&solo.pool)
                        .await
                        .unwrap();
                }
            }
        };
        let (_, running) = lobby
            .create_and_start_match(
                "Alice",
                "Solo",
                "Two Player Duel",
                "Constructed - Freeform",
                json!({"lines": true}),
                default_solo_seats("Alice"),
            )
            .unwrap();
        played(running.clone(), "Alice", 30).await;
        for days in 0..6 {
            // one player, however the name is written
            played(format!("alice-{days}"), if days % 2 == 0 { "Alice" } else { "alice" }, days).await;
        }
        played("bob-6".into(), "Bob", 6).await;
        played("bob-8".into(), "Bob", 8).await;

        // an old row under another name doesn't take the owner's turns with it
        sqlx::query("INSERT INTO `solo_turns` VALUES ('alice-0', 0, '', '', '{}', ?)")
            .bind(now - 30 * day)
            .execute(&solo.pool)
            .await
            .unwrap();

        solo.prune_turns(now).await;
        assert!(solo.stored_turns("alice-0", "").await.is_empty());
        let kept: Vec<String> = sqlx::query_scalar("SELECT DISTINCT `gameId` FROM `solo_turns` ORDER BY `gameId`")
            .fetch_all(&solo.pool)
            .await
            .unwrap();
        let mut expected: Vec<String> = (0..5).map(|days| format!("alice-{days}")).collect();
        expected.extend(["bob-6".to_string(), running.clone()]);
        expected.sort();
        assert_eq!(kept, expected, "the newest five, a week back, and the game being played");
        for id in &kept {
            assert_eq!(solo.stored_turns(id, if id == "bob-6" { "Bob" } else { "Alice" }).await.len(), 2, "{id}");
            if id != "alice-0" {
                assert_eq!(games.recorded_turns(id).len(), 2, "{id}");
            }
        }
        assert!(games.recorded_turns("alice-5").is_empty() && games.recorded_turns("bob-8").is_empty());

        // recording a turn removes old ones by itself, at most once an hour
        played("bob-9".into(), "Bob", 9).await;
        solo.record_turn(&running, None, 3, "", &json!({"turn": 3})).await;
        assert!(solo.stored_turns("bob-9", "Bob").await.is_empty());
        played("bob-9".into(), "Bob", 9).await;
        solo.record_turn(&running, None, 4, "", &json!({"turn": 4})).await;
        assert_eq!(solo.stored_turns("bob-9", "Bob").await.len(), 2);
    }

    #[tokio::test]
    async fn a_carried_on_game_keeps_its_players_earlier_turns() {
        let sessions = SessionManager::in_memory(ServerConfig::default()).await.unwrap();
        let lobby = LobbyManager::in_memory(sessions.clone(), EventManager::new()).await.unwrap();
        let games = GameManager::new(std::env::temp_dir(), sessions.clone(), lobby.clone());
        let solo = SoloManager::in_memory(sessions.clone(), lobby.clone(), games.clone()).await.unwrap();
        let caller = |name: &str| Caller { user: Some(name.into()), ..Caller::default() };
        let (alice, bob) = (caller("Alice"), caller("Bob"));
        // a turn as the gateway reports it: to the game manager's memory, then to the database
        let host_turn = |gid: String, turn: i64, seed: i64| {
            let (solo, games) = (solo.clone(), games.clone());
            async move {
                let line = json!({"turn": turn, "calls": [], "start": {"gameId": gid, "seed": seed, "seats": []}});
                let params = vec![json!(gid), json!(""), json!(turn), json!("p"), line.clone()];
                games.call(&Caller::default(), &req("hostGameTurn", params)).await;
                solo.record_turn(&gid, None, turn, "p", &line).await;
            }
        };
        let numbers = |turns: Vec<Value>| turns.iter().map(|t| t["turn"].as_i64().unwrap()).collect::<Vec<_>>();
        let new_game = |outcome: Outcome| match outcome {
            Outcome::Result(v) => v["gameId"].as_str().unwrap().to_string(),
            other => panic!("expected a new game: {other:?}"),
        };

        let (_, first) = lobby
            .create_and_start_match(
                "Alice",
                "Solo",
                "Two Player Duel",
                "Constructed - Freeform",
                json!({"lines": true}),
                default_solo_seats("Alice"),
            )
            .unwrap();
        // played to turn 4, rolled back to turn 2, and on to turn 3 again
        for (turn, seed) in [(1, 1), (2, 1), (3, 1), (4, 1), (2, 2), (3, 2)] {
            host_turn(first.clone(), turn, seed).await;
        }

        let forked = new_game(solo.call(&alice, &req("soloFork", vec![json!(first)])).await);
        host_turn(forked.clone(), 3, 2).await;
        let turns = games.recorded_turns(&forked);
        assert_eq!(numbers(turns.clone()), [1, 2, 3], "each turn once, without the ones rolled back");
        assert_eq!(turns[1]["line"]["start"]["seed"], 2, "turn 2 as it was played last");
        assert_eq!(numbers(solo.stored_turns(&forked, "Alice").await), [1, 2, 3], "kept across a restart too");

        // a save of the carried-on game, resumed
        solo.call(&alice, &req("soloSaveAndLeave", vec![json!(forked)])).await;
        let Outcome::Result(saves) = solo.call(&alice, &req("soloSaves", vec![])).await else { panic!("no saves") };
        let resumed = new_game(solo.call(&alice, &req("soloResume", vec![saves[0]["id"].clone()])).await);
        assert_eq!(numbers(games.recorded_turns(&resumed)), [1, 2]);

        let what_if = new_game(solo.call(&alice, &req("soloWhatIf", vec![json!(forked), json!(2)])).await);
        assert_eq!(numbers(games.recorded_turns(&what_if)), [1], "only the turns before the one played again");

        // another player can't carry the game on, so gets none of its turns
        let theirs = solo.call(&bob, &req("soloWhatIf", vec![json!(forked), json!(3)])).await;
        assert!(matches!(theirs, Outcome::Error { .. }), "{theirs:?}");
    }

    #[tokio::test]
    async fn solo_save_resume_fork_what_if_and_turn_persistence() {
        use crate::session::PushEvent;

        let sessions = SessionManager::in_memory(ServerConfig::default()).await.unwrap();
        let lobby = LobbyManager::in_memory(sessions.clone(), EventManager::new()).await.unwrap();
        let games = GameManager::new(std::env::temp_dir(), sessions.clone(), lobby.clone());
        let solo = SoloManager::in_memory(sessions.clone(), lobby.clone(), games).await.unwrap();

        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        sessions.register_connection(1, "127.0.0.1", tx);
        let alice = Caller { user: Some("Alice".into()), ip: "127.0.0.1".into(), connection: 1, ..Caller::default() };
        sessions.call(&alice, &req("connectUser", vec![json!("Alice"), json!(""), json!("s1")])).await;

        // Start an active solo lobby table
        let (_, orig_gid) = lobby
            .create_and_start_match(
                "Alice",
                "Free Play Test",
                "Two Player Duel",
                "Constructed - Freeform",
                json!({"lines": true}),
                default_solo_seats("Alice"),
            )
            .unwrap();
        let _ = rx.try_recv().unwrap(); // HOST_GAME
        let _ = rx.try_recv().unwrap(); // START_GAME

        // Persist turns to solo_turns table directly (even with no GameManager memory entry)
        solo.record_turn(
            &orig_gid,
            None,
            1,
            "p-alice",
            &json!({"turn": 1, "calls": [], "start": {"gameId": orig_gid, "seed": 7, "seats": []}}),
        )
        .await;
        solo.record_turn(
            &orig_gid,
            None,
            2,
            "p-bot",
            &json!({"turn": 2, "calls": [], "start": {"gameId": orig_gid, "seed": 7, "seats": []}}),
        )
        .await;

        let Outcome::Result(turns) = solo.call(&alice, &req("soloTurns", vec![json!(orig_gid)])).await else {
            panic!("expected soloTurns");
        };
        assert_eq!(turns.as_array().unwrap().len(), 2);
        assert_eq!(turns[1]["turn"], 2);

        // soloSaveAndLeave persists save, sends HOST_GAME_QUIT, closes the table, and resets presence to Connected
        assert_eq!(
            solo.call(&alice, &req("soloSaveAndLeave", vec![json!(orig_gid), json!("s1")])).await,
            Outcome::Result(json!(true))
        );
        assert!(lobby.table_for_game(&orig_gid).is_none(), "table should be closed on save-and-leave");
        let alice_state = || {
            sessions.online_sessions().into_iter().find(|s| s.user_name.eq_ignore_ascii_case("Alice")).map(|s| s.state)
        };
        assert_eq!(alice_state().as_deref(), Some("Connected"));
        let PushEvent::Event(quit_ev) = rx.try_recv().unwrap() else { panic!("expected HOST_GAME_QUIT") };
        assert_eq!(quit_ev["method"], "HOST_GAME_QUIT");
        assert_eq!(quit_ev["objectId"], orig_gid);

        let Outcome::Result(saves) = solo.call(&alice, &req("soloSaves", vec![])).await else {
            panic!("expected soloSaves");
        };
        assert_eq!(saves.as_array().unwrap().len(), 1);
        let save_id = saves[0]["id"].as_str().unwrap().to_string();

        // soloResume spawns a real LobbyManager table with the saved prelude
        let Outcome::Result(resumed) = solo.call(&alice, &req("soloResume", vec![json!(save_id)])).await else {
            panic!("expected soloResume");
        };
        let res_tid = resumed["tableId"].as_str().unwrap();
        let res_gid = resumed["gameId"].as_str().unwrap().to_string();
        let res_table = lobby.table_for_game(&res_gid).expect("soloResume should create real lobby table");
        assert_eq!(res_table.table_id, res_tid);
        assert_eq!(alice_state().as_deref(), Some("Dueling"));
        let PushEvent::Event(res_host) = rx.try_recv().unwrap() else { panic!("expected HOST_GAME") };
        assert_eq!(res_host["method"], "HOST_GAME");
        assert_eq!(res_host["data"]["prelude"]["turn"], 2);
        let PushEvent::Event(res_start) = rx.try_recv().unwrap() else { panic!("expected START_GAME") };
        assert_eq!(res_start["method"], "START_GAME");

        // soloFork spawns a new real table, closes the forked game, and preserves Dueling presence
        let Outcome::Result(forked) = solo.call(&alice, &req("soloFork", vec![json!(res_gid), json!("s1")])).await
        else {
            panic!("expected soloFork");
        };
        let fork_gid = forked["gameId"].as_str().unwrap().to_string();
        assert!(lobby.table_for_game(&fork_gid).is_some(), "soloFork should create new lobby table");
        assert!(lobby.table_for_game(&res_gid).is_none(), "soloFork should close old table");
        assert_eq!(alice_state().as_deref(), Some("Dueling"), "soloFork must not clobber Dueling state");
        let PushEvent::Event(f_host) = rx.try_recv().unwrap() else { panic!("expected fork HOST_GAME") };
        assert_eq!(f_host["method"], "HOST_GAME");
        let PushEvent::Event(f_start) = rx.try_recv().unwrap() else { panic!("expected fork START_GAME") };
        assert_eq!(f_start["method"], "START_GAME");
        let PushEvent::Event(f_quit) = rx.try_recv().unwrap() else { panic!("expected old HOST_GAME_QUIT") };
        assert_eq!(f_quit["method"], "HOST_GAME_QUIT");
        assert_eq!(f_quit["objectId"], res_gid);

        // soloWhatIf on a live game saves+closes it while preserving Dueling presence for the new what-if table
        let Outcome::Result(wi) =
            solo.call(&alice, &req("soloWhatIf", vec![json!(fork_gid), json!(1), json!("s1")])).await
        else {
            panic!("expected soloWhatIf");
        };
        let wi_gid = wi["gameId"].as_str().unwrap();
        assert!(lobby.table_for_game(wi_gid).is_some(), "soloWhatIf should create real lobby table");
        assert!(lobby.table_for_game(&fork_gid).is_none(), "soloWhatIf should close branched live table");
        assert_eq!(alice_state().as_deref(), Some("Dueling"), "soloWhatIf must not clobber Dueling state");
        let PushEvent::Event(wi_host) = rx.try_recv().unwrap() else { panic!("expected what-if HOST_GAME") };
        assert_eq!(wi_host["method"], "HOST_GAME");
        assert!(wi_host["data"].get("career").is_none());
        let PushEvent::Event(wi_start) = rx.try_recv().unwrap() else { panic!("expected what-if START_GAME") };
        assert_eq!(wi_start["method"], "START_GAME");
        let PushEvent::Event(wi_quit) = rx.try_recv().unwrap() else { panic!("expected branched HOST_GAME_QUIT") };
        assert_eq!(wi_quit["method"], "HOST_GAME_QUIT");
        assert_eq!(wi_quit["objectId"], fork_gid);

        // soloWhatIf on a finished/saved game restores the specific requested turn prelude
        let Outcome::Result(wi2) =
            solo.call(&alice, &req("soloWhatIf", vec![json!(orig_gid), json!(1), json!("s1")])).await
        else {
            panic!("expected soloWhatIf from orig_gid");
        };
        let wi2_gid = wi2["gameId"].as_str().unwrap();
        assert!(lobby.table_for_game(wi2_gid).is_some(), "soloWhatIf should create real lobby table");
        let PushEvent::Event(wi2_host) = rx.try_recv().unwrap() else { panic!("expected what-if2 HOST_GAME") };
        assert_eq!(wi2_host["data"]["prelude"]["turn"], 1);
        let PushEvent::Event(wi2_start) = rx.try_recv().unwrap() else { panic!("expected what-if2 START_GAME") };
        assert_eq!(wi2_start["method"], "START_GAME");
    }

    #[tokio::test]
    async fn solo_game_rpcs_reject_other_players_and_multiplayer_tables() {
        let sessions = SessionManager::in_memory(ServerConfig::default()).await.unwrap();
        let lobby = LobbyManager::in_memory(sessions.clone(), EventManager::new()).await.unwrap();
        let games = GameManager::new(std::env::temp_dir(), sessions.clone(), lobby.clone());
        let solo = SoloManager::in_memory(sessions.clone(), lobby.clone(), games.clone()).await.unwrap();

        let (tx_a, mut rx_a) = tokio::sync::mpsc::unbounded_channel();
        sessions.register_connection(1, "127.0.0.1", tx_a);
        let alice = Caller { user: Some("Alice".into()), ip: "127.0.0.1".into(), connection: 1, ..Caller::default() };
        sessions.call(&alice, &req("connectUser", vec![json!("Alice"), json!(""), json!("sa")])).await;

        let (tx_b, _rx_b) = tokio::sync::mpsc::unbounded_channel();
        sessions.register_connection(2, "127.0.0.1", tx_b);
        let bob = Caller { user: Some("Bob".into()), ip: "127.0.0.1".into(), connection: 2, ..Caller::default() };
        sessions.call(&bob, &req("connectUser", vec![json!("Bob"), json!(""), json!("sb")])).await;

        let (alice_tid, alice_gid) = lobby
            .create_and_start_match(
                "Alice",
                "Alice Solo",
                "Two Player Duel",
                "Constructed - Freeform",
                json!({"lines": true}),
                default_solo_seats("Alice"),
            )
            .unwrap();
        let _ = rx_a.try_recv().unwrap(); // HOST_GAME
        let _ = rx_a.try_recv().unwrap(); // START_GAME

        let turn_line = json!({"turn": 1, "calls": [], "start": {"gameId": alice_gid, "seed": 42, "seats": [{"name": "Alice", "human": true}]}});
        // Populate both GameManager memory and solo_turns DB
        let _ = games
            .call(
                &alice,
                &req("hostGameTurn", vec![json!(alice_gid), json!("tok"), json!(1), json!("p-a"), turn_line.clone()]),
            )
            .await;
        solo.record_turn(&alice_gid, None, 1, "p-a", &turn_line).await;

        let assert_denied = |out: Outcome, label: &str| match out {
            Outcome::Error { code, .. } => assert_eq!(code, NOT_AUTHORIZED, "{label} should return NOT_AUTHORIZED"),
            other => panic!("{label} should be denied, got {other:?}"),
        };

        // Running solo game: Bob is refused on every solo game/table RPC
        assert_denied(solo.call(&bob, &req("soloTurns", vec![json!(alice_gid)])).await, "bob soloTurns live");
        assert_denied(
            solo.call(&bob, &req("soloWhatIf", vec![json!(alice_gid), json!(1)])).await,
            "bob soloWhatIf live",
        );
        assert_denied(solo.call(&bob, &req("soloFork", vec![json!(alice_gid)])).await, "bob soloFork live");
        assert_denied(solo.call(&bob, &req("soloSaveAndLeave", vec![json!(alice_gid)])).await, "bob saveAndLeave live");
        assert_denied(
            solo.call(&bob, &req("soloTableMark", vec![json!(alice_tid), json!("g"), json!("a")])).await,
            "bob soloTableMark live",
        );
        assert!(lobby.table_for_game(&alice_gid).is_some(), "Alice's live table must remain open");
        assert!(rx_a.try_recv().is_err(), "Alice must not receive unsolicited events from Bob");
        let Outcome::Result(bob_saves) = solo.call(&bob, &req("soloSaves", vec![])).await else {
            panic!("expected soloSaves");
        };
        assert_eq!(bob_saves.as_array().unwrap().len(), 0);

        // Finished solo game: close Alice's table while turns stay in memory + DB
        lobby.close_table_for_game(&alice_gid, true);
        assert_denied(solo.call(&bob, &req("soloTurns", vec![json!(alice_gid)])).await, "bob soloTurns finished");
        assert_denied(
            solo.call(&bob, &req("soloWhatIf", vec![json!(alice_gid), json!(1)])).await,
            "bob soloWhatIf finished",
        );
        assert_denied(solo.call(&bob, &req("soloFork", vec![json!(alice_gid)])).await, "bob soloFork finished");
        assert!(rx_a.try_recv().is_err(), "Alice must not receive START_GAME from Bob on finished game");

        // Alice can still inspect and branch her own finished game
        let Outcome::Result(a_turns) = solo.call(&alice, &req("soloTurns", vec![json!(alice_gid)])).await else {
            panic!("alice should read own finished turns");
        };
        assert_eq!(a_turns.as_array().unwrap().len(), 1);
        let Outcome::Result(a_wi) = solo.call(&alice, &req("soloWhatIf", vec![json!(alice_gid), json!(1)])).await
        else {
            panic!("alice should launch what-if from own finished game");
        };
        assert!(a_wi["gameId"].as_str().is_some());
        let _ = rx_a.try_recv(); // HOST_GAME
        let _ = rx_a.try_recv(); // START_GAME

        // Human-vs-human table: neither player may use solo RPCs on it
        let pvp_seats = vec![
            SeatLaunch {
                name: "Alice".into(),
                player_type: "HUMAN".into(),
                skill: 6,
                deck: default_solo_deck("Mountain", "Raging Goblin", "Lightning Bolt"),
            },
            SeatLaunch {
                name: "Bob".into(),
                player_type: "HUMAN".into(),
                skill: 6,
                deck: default_solo_deck("Forest", "Grizzly Bears", "Giant Growth"),
            },
        ];
        let (_, pvp_gid) = lobby
            .create_and_start_match(
                "Alice",
                "PvP Duel",
                "Two Player Duel",
                "Constructed - Freeform",
                json!({"lines": true}),
                pvp_seats,
            )
            .unwrap();
        for (who, label) in [(&alice, "alice"), (&bob, "bob")] {
            assert_denied(solo.call(who, &req("soloTurns", vec![json!(pvp_gid)])).await, &format!("{label} pvp turns"));
            assert_denied(
                solo.call(who, &req("soloWhatIf", vec![json!(pvp_gid)])).await,
                &format!("{label} pvp whatIf"),
            );
            assert_denied(solo.call(who, &req("soloFork", vec![json!(pvp_gid)])).await, &format!("{label} pvp fork"));
            assert_denied(
                solo.call(who, &req("soloSaveAndLeave", vec![json!(pvp_gid)])).await,
                &format!("{label} pvp saveAndLeave"),
            );
        }
    }

    #[tokio::test]
    async fn puzzle_export_and_solo_ops_reject_competitive_and_non_solo_tables() {
        let sessions = SessionManager::in_memory(ServerConfig::default()).await.unwrap();
        let lobby = LobbyManager::in_memory(sessions.clone(), EventManager::new()).await.unwrap();
        let games = GameManager::new(std::env::temp_dir(), sessions.clone(), lobby.clone());
        let solo = SoloManager::in_memory(sessions.clone(), lobby.clone(), games).await.unwrap();
        solo.set_host_runtime(Arc::new(MockHostRuntime { delay_ms: 0 }));

        let (tx_a, _rx_a) = tokio::sync::mpsc::unbounded_channel();
        let (tx_b, _rx_b) = tokio::sync::mpsc::unbounded_channel();
        sessions.register_connection(1, "127.0.0.1", tx_a);
        sessions.register_connection(2, "127.0.0.1", tx_b);
        let alice = Caller { user: Some("Alice".into()), ip: "127.0.0.1".into(), connection: 1, ..Caller::default() };
        let bob = Caller { user: Some("Bob".into()), ip: "127.0.0.1".into(), connection: 2, ..Caller::default() };
        sessions.call(&alice, &req("connectUser", vec![json!("Alice"), json!(""), json!("s1")])).await;
        sessions.call(&bob, &req("connectUser", vec![json!("Bob"), json!(""), json!("s2")])).await;

        // Every competitive/noPractice flag blocks gamePuzzleExport; competitive flags also block saveAndLeave and fork.
        let blocked_options = [
            ("rated", json!({"rated": true})),
            ("ladder", json!({"ladder": true})),
            ("career", json!({"career": {"user": "Alice", "kind": "duel"}})),
            ("careerPayout", json!({"careerPayout": true})),
            ("payout", json!({"payout": {"coins": 20}})),
            ("tournamentId", json!({"tournamentId": "t-1"})),
        ];
        for (label, opts) in blocked_options {
            let (_, gid) = lobby
                .create_and_start_match(
                    "Alice",
                    label,
                    "Two Player Duel",
                    "Constructed - Freeform",
                    opts,
                    default_solo_seats("Alice"),
                )
                .unwrap();
            assert!(
                matches!(
                    solo.call(&alice, &req("gamePuzzleExport", vec![json!(gid), json!("s1")])).await,
                    Outcome::Error { .. }
                ),
                "gamePuzzleExport must reject {label}"
            );
            assert!(
                matches!(
                    solo.call(&alice, &req("soloSaveAndLeave", vec![json!(gid), json!("s1")])).await,
                    Outcome::Error { .. }
                ),
                "soloSaveAndLeave must reject {label}"
            );
            assert!(
                matches!(
                    solo.call(&alice, &req("soloFork", vec![json!(gid), json!("s1")])).await,
                    Outcome::Error { .. }
                ),
                "soloFork must reject {label}"
            );
        }

        // noPractice alone also blocks gamePuzzleExport.
        let (_, np_gid) = lobby
            .create_and_start_match(
                "Alice",
                "NoPractice",
                "Two Player Duel",
                "Constructed - Freeform",
                json!({"noPractice": true}),
                default_solo_seats("Alice"),
            )
            .unwrap();
        assert!(matches!(
            solo.call(&alice, &req("gamePuzzleExport", vec![json!(np_gid), json!("s1")])).await,
            Outcome::Error { .. }
        ));

        // Non-owner and PvP tables block gamePuzzleExport.
        let (_, alice_gid) = lobby
            .create_and_start_match(
                "Alice",
                "Alice Solo",
                "Two Player Duel",
                "Constructed - Freeform",
                json!({"lines": true}),
                default_solo_seats("Alice"),
            )
            .unwrap();
        assert!(matches!(
            solo.call(&bob, &req("gamePuzzleExport", vec![json!(alice_gid), json!("s2")])).await,
            Outcome::Error { .. }
        ));

        let pvp_seats = vec![
            SeatLaunch {
                name: "Alice".into(),
                player_type: "HUMAN".into(),
                skill: 6,
                deck: default_solo_deck("Mountain", "Raging Goblin", "Lightning Bolt"),
            },
            SeatLaunch {
                name: "Bob".into(),
                player_type: "HUMAN".into(),
                skill: 6,
                deck: default_solo_deck("Forest", "Grizzly Bears", "Giant Growth"),
            },
        ];
        let (_, pvp_gid) = lobby
            .create_and_start_match(
                "Alice",
                "PvP Export",
                "Two Player Duel",
                "Constructed - Freeform",
                json!({"lines": true}),
                pvp_seats,
            )
            .unwrap();
        assert!(matches!(
            solo.call(&alice, &req("gamePuzzleExport", vec![json!(pvp_gid), json!("s1")])).await,
            Outcome::Error { .. }
        ));

        // soloResume strips competitive option keys stored in a saved game.
        let poisoned = json!({
            "tableName": "Poisoned Save",
            "gameType": "Two Player Duel",
            "deckType": "Constructed - Freeform",
            "options": {
                "rated": true,
                "ladder": true,
                "career": {"user": "Alice"},
                "careerPayout": true,
                "payout": {"coins": 500},
                "tournamentId": "t-9",
                "lines": true
            }
        });
        sqlx::query(
            "INSERT INTO `solo_saves` (`id`, `user`, `name`, `format`, `turn`, `updatedAt`, `data`) \
             VALUES ('save-poison', 'Alice', 'Poisoned', 'Constructed - Freeform', 1, 1, ?)",
        )
        .bind(poisoned.to_string())
        .execute(solo.pool())
        .await
        .unwrap();
        let Outcome::Result(resumed) = solo.call(&alice, &req("soloResume", vec![json!("save-poison")])).await else {
            panic!("expected soloResume to succeed with stripped options");
        };
        let res_table = lobby.table_for_game(resumed["gameId"].as_str().unwrap()).expect("resumed table");
        assert!(!is_competitive_options(&res_table.options));
        assert_eq!(res_table.options.get("lines"), Some(&json!(true)));
    }

    #[tokio::test]
    async fn solo_turns_and_what_if_reject_competitive_and_expand_caps_cards() {
        let sessions = SessionManager::in_memory(ServerConfig::default()).await.unwrap();
        let lobby = LobbyManager::in_memory(sessions.clone(), EventManager::new()).await.unwrap();
        let games = GameManager::new(std::env::temp_dir(), sessions.clone(), lobby.clone());
        let solo = SoloManager::in_memory(sessions.clone(), lobby.clone(), games).await.unwrap();

        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        sessions.register_connection(1, "127.0.0.1", tx);
        let alice = Caller { user: Some("Alice".into()), ip: "127.0.0.1".into(), connection: 1, ..Caller::default() };
        sessions.call(&alice, &req("connectUser", vec![json!("Alice"), json!(""), json!("s1")])).await;

        let (_, gid) = lobby
            .create_and_start_match(
                "Alice",
                "Ranked Career",
                "Two Player Duel",
                "Constructed - Freeform",
                json!({"career": {"user": "Alice", "kind": "duel"}}),
                default_solo_seats("Alice"),
            )
            .unwrap();
        assert!(matches!(
            solo.call(&alice, &req("soloTurns", vec![json!(gid)])).await,
            Outcome::Error { code, .. } if code == NOT_AUTHORIZED
        ));
        assert!(matches!(
            solo.call(&alice, &req("soloWhatIf", vec![json!(gid), json!(1)])).await,
            Outcome::Error { code, .. } if code == NOT_AUTHORIZED
        ));

        let huge_deck = json!({
            "cards": (0..50).map(|i| json!({"cardName": format!("Card {i}"), "amount": 100})).collect::<Vec<_>>()
        });
        let expanded = expand_deck_section(Some(&huge_deck), "cards");
        assert_eq!(expanded.len(), crate::validate::MAX_CARDS_PER_DECK);

        // metaDeck populates cache and returns cleanly on repeated calls
        let Outcome::Result(_) = solo.call(&alice, &req("metaDeck", vec![json!("missing.dck")])).await else {
            panic!("expected metaDeck result");
        };
        assert!(solo.career_data.read().unwrap().is_some());
    }
}
