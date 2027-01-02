//! Stage 3B: Lobby rooms, tables, seats, match launching, sideboarding, chat,
//! presence (`db/web_presence.db`), finished match records (`db/table_record.db`),
//! player stats (`db/user_stats.db`), and the 26 `Lobby` RPCs.

use crate::event::EventManager;
use crate::limited::deck_lists_to_deck_view;
use crate::session::{now_ms, SessionManager};
use playmat_protocol::handlers::Caller;
use playmat_protocol::jsonrpc::{Outcome, Request, INTERNAL_ERROR, INVALID_PARAMS, METHOD_NOT_FOUND, NOT_AUTHORIZED};
use serde_json::{json, Value};
use sqlx::sqlite::{SqliteConnectOptions, SqlitePool, SqlitePoolOptions};
use sqlx::Row;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tracing::{info, warn};

const MAX_CHAT_MESSAGE_CHARS: usize = 500;
const MAX_DECK_JSON_BYTES: usize = 512 * 1024;
const COMPETITIVE_OPTION_KEYS: &[&str] = &["rated", "ladder", "career", "careerPayout", "payout", "tournamentId"];

fn has_option_key(opts: &Value, key: &str) -> bool {
    opts.get(key).is_some_and(|v| !v.is_null() && *v != Value::Bool(false))
}

fn is_competitive_options(opts: &Value) -> bool {
    COMPETITIVE_OPTION_KEYS.iter().any(|k| has_option_key(opts, k))
}

fn is_system_managed_table(opts: &Value) -> bool {
    has_option_key(opts, "ladder") || has_option_key(opts, "career") || has_option_key(opts, "tournamentId")
}

fn escape_html(message: &str) -> String {
    let mut escaped = String::with_capacity(message.len());
    for ch in message.chars() {
        match ch {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&#39;"),
            c => escaped.push(c),
        }
    }
    escaped
}

fn deck_multiset(
    main: &[String],
    sideboard: &[String],
    commanders: &[String],
    exclude_basics: bool,
) -> BTreeMap<String, usize> {
    let mut counts = BTreeMap::new();
    for card in main.iter().chain(sideboard.iter()).chain(commanders.iter()) {
        let trimmed = card.trim();
        if trimmed.is_empty() {
            continue;
        }
        if exclude_basics && crate::limited::is_basic_land_name(trimmed) {
            continue;
        }
        *counts.entry(trimmed.to_ascii_lowercase()).or_insert(0) += 1;
    }
    counts
}

const SAFE_CREATE_TABLE_OPTIONS: &[&str] = &[
    "name",
    "gameType",
    "deckType",
    "winsNeeded",
    "freeMulligans",
    "mulliganType",
    "customStartLifeEnabled",
    "customStartLife",
    "customStartHandSizeEnabled",
    "customStartHandSize",
    "planeChase",
    "password",
    "limited",
    "rollbackTurnsAllowed",
    "seed",
    "spectatorsAllowed",
    "matchTimeLimit",
    "matchBufferTime",
    "attackOption",
    "range",
    "skillLevel",
    "quitRatio",
    "minimumRating",
    "edhPowerLevel",
    "bannedUsers",
    "playerTypes",
    "localAi",
    "numPlayers",
    "startingLife",
    "rollbackTurns",
    "startHandSize",
    "mulliganKind",
    "priorityTime",
    "bufferTime",
    "aiSkill",
    "allyTeams",
];

fn sanitize_create_table_options(raw: Option<&Value>) -> Value {
    let mut out = serde_json::Map::new();
    if let Some(map) = raw.and_then(Value::as_object) {
        for (k, v) in map {
            if SAFE_CREATE_TABLE_OPTIONS.contains(&k.as_str()) {
                out.insert(k.clone(), v.clone());
            }
        }
    }
    Value::Object(out)
}

pub const MAIN_ROOM_ID: &str = "00000000-0000-4000-8000-000000000001";
pub const MAIN_ROOM_CHAT_ID: &str = "00000000-0000-4000-8000-000000000002";

/// All 26 `Lobby` RPCs.
pub const METHODS: &[&str] = &[
    "roomGetUsers",
    "presenceGet",
    "presenceSet",
    "playerDirectory",
    "roomGetAllTables",
    "roomGetTableById",
    "roomGetFinishedMatches",
    "roomCreateTable",
    "roomJoinTable",
    "roomLeaveTableOrTournament",
    "roomWatchTable",
    "matchStart",
    "tableSwapSeats",
    "tableRemove",
    "tableIsOwner",
    "deckSubmit",
    "submitDeck",
    "deckSave",
    "chatJoin",
    "chatLeave",
    "chatSendMessage",
    "chatSetIgnored",
    "chatFindByGame",
    "chatFindByTable",
    "chatFindByTournament",
    "chatFindByRoom",
];

/// Extracts unique `{ name, setCode, cardNumber }` image-warm entries from wire deck JSONs (`cards` + `sideboard`).
/// Only call this with AI/encounter decks or the caller's own server-assigned deck, never another human's hidden deck.
pub fn warm_from_decks<'a>(decks: impl IntoIterator<Item = &'a Value>) -> Vec<Value> {
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for deck in decks {
        for field in ["cards", "sideboard"] {
            let Some(items) = deck.get(field).and_then(Value::as_array) else { continue };
            for item in items {
                let name = item
                    .get("cardName")
                    .or_else(|| item.get("name"))
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .unwrap_or("");
                if name.is_empty() {
                    continue;
                }
                let set_code = item
                    .get("setCode")
                    .or_else(|| item.get("expansionSetCode"))
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .unwrap_or("");
                let card_number = item.get("cardNumber").and_then(Value::as_str).map(str::trim).unwrap_or("");
                if !seen.insert((name.to_string(), set_code.to_string(), card_number.to_string())) {
                    continue;
                }
                let mut entry = serde_json::Map::new();
                entry.insert("name".into(), json!(name));
                if !set_code.is_empty() {
                    entry.insert("setCode".into(), json!(set_code));
                }
                if !card_number.is_empty() {
                    entry.insert("cardNumber".into(), json!(card_number));
                }
                out.push(Value::Object(entry));
            }
        }
    }
    out
}

#[derive(Debug, Clone)]
pub struct SeatLaunch {
    pub name: String,
    pub player_type: String,
    pub skill: i64,
    pub deck: Value,
}

#[derive(Debug, Clone)]
pub struct TableSeat {
    pub index: usize,
    pub player_name: Option<String>,
    pub player_type: String,
    pub skill: i64,
    pub deck: Option<Value>,
    /// Immutable Game 1 base deck snapshot (used to reset AI seats cleanly before Bo3 sideboarding).
    pub base_deck: Option<Value>,
    pub player_id: Option<String>,
    pub wins: usize,
    pub time_left_secs: Option<u32>,
    pub game1_pool: Option<BTreeMap<String, usize>>,
}

#[derive(Debug, Clone)]
pub struct TableEntry {
    pub table_id: String,
    pub room_id: String,
    pub chat_id: String,
    pub name: String,
    pub owner: String,
    pub game_type: String,
    pub deck_type: String,
    pub state: String,
    pub password: String,
    pub match_id: Option<String>,
    pub game_id: Option<String>,
    pub games: Vec<String>,
    pub wins_needed: usize,
    pub chooser: Option<String>,
    pub pending_sideboard: HashSet<String>,
    pub created_at: i64,
    pub options: Value,
    pub seats: Vec<TableSeat>,
    pub saved_decks: HashMap<String, Value>,
    pub watchers: HashSet<String>,
}

impl TableEntry {
    pub fn to_view(&self) -> Value {
        let seat_views: Vec<Value> = self
            .seats
            .iter()
            .map(|s| {
                let occupied = s.player_name.is_some();
                json!({
                    "seatNumber": s.index,
                    "playerName": s.player_name.as_deref().unwrap_or(""),
                    "playerType": s.player_type,
                    "skill": s.skill,
                    "flagName": if occupied { "world" } else { "" },
                    "history": "",
                    "generalRating": if occupied { 1500 } else { 0 },
                    "constructedRating": if occupied { 1500 } else { 0 },
                    "limitedRating": if occupied { 1500 } else { 0 },
                })
            })
            .collect();
        let games: Vec<String> =
            if self.games.is_empty() { self.game_id.iter().cloned().collect() } else { self.games.clone() };
        let filled = self.seats.iter().filter(|s| s.player_name.is_some()).count();
        let seats_info = format!("{}/{}", filled, self.seats.len());
        let table_state_text = if self.state == "WAITING" || self.state == "READY_TO_START" {
            format!("{} ({})", self.state, seats_info)
        } else {
            self.state.clone()
        };
        let mut controller_name = self.owner.clone();
        for s in &self.seats {
            if let Some(pname) = &s.player_name {
                if !pname.eq_ignore_ascii_case(&self.owner) {
                    controller_name.push_str(", ");
                    controller_name.push_str(pname);
                }
            }
        }
        let spectators_allowed = self.options.get("spectatorsAllowed").and_then(Value::as_bool).unwrap_or(true);
        let limited = self.options.get("limited").and_then(Value::as_bool).unwrap_or(false);
        let rated = self.options.get("rated").and_then(Value::as_bool).unwrap_or(false);
        let skill_level = self.options.get("skillLevel").and_then(Value::as_str).unwrap_or("CASUAL");
        json!({
            "tableId": self.table_id,
            "roomId": self.room_id,
            "tableName": self.name,
            "controllerName": controller_name,
            "gameType": self.game_type,
            "deckType": self.deck_type,
            "tableState": self.state,
            "tableStateText": table_state_text,
            "passworded": !self.password.is_empty(),
            "seats": seat_views,
            "seatsInfo": seats_info,
            "seatsCount": self.seats.len(),
            "filledSeats": filled,
            "games": games,
            "winsNeeded": self.wins_needed,
            "createTime": self.created_at,
            "isTournament": false,
            "spectatorsAllowed": spectators_allowed,
            "limited": limited,
            "rated": rated,
            "quitRatio": 0,
            "minimumRating": 0,
            "skillLevel": skill_level,
            "additionalInfoShort": "",
            "additionalInfoFull": "",
            "chatId": self.chat_id,
        })
    }
}

#[derive(Debug, Clone)]
pub struct SeatScore {
    pub player_name: String,
    pub human: bool,
    pub wins: usize,
}

#[derive(Debug, Clone)]
pub struct MatchEndOutcome {
    pub table_id: String,
    pub match_id: Option<String>,
    pub table_name: String,
    pub game_type: String,
    pub deck_type: String,
    pub options: Value,
    pub seats: Vec<SeatScore>,
    pub wins_needed: usize,
    pub match_over: bool,
    pub match_winner: Option<String>,
    pub finished: Option<FinishedMatch>,
}

#[derive(Debug, Clone)]
pub struct FinishedMatch {
    pub table_id: String,
    pub name: String,
    pub game_type: String,
    pub deck_type: String,
    pub players: String,
    pub result: String,
    pub games: Vec<String>,
    pub start_time: i64,
    pub end_time: i64,
}

impl FinishedMatch {
    pub fn to_view(&self) -> Value {
        json!({
            "matchId": self.table_id,
            "tableId": self.table_id,
            "matchName": self.name,
            "gameType": self.game_type,
            "deckType": self.deck_type,
            "players": self.players,
            "result": self.result,
            "games": self.games,
            "isTournament": false,
            "rated": false,
            "replayAvailable": false,
            "startTime": self.start_time,
            "endTime": self.end_time,
        })
    }
}

struct ChatRoom {
    members: HashSet<String>,
    history: Vec<Value>,
}

struct LobbyState {
    tables: HashMap<String, TableEntry>,
    game_to_table: HashMap<String, String>,
    finished: Vec<FinishedMatch>,
    chats: HashMap<String, ChatRoom>,
    ignored: HashMap<String, HashSet<String>>,
    presence_cache: HashMap<String, String>,
}

impl LobbyState {
    fn new() -> Self {
        let mut chats = HashMap::new();
        chats.insert(MAIN_ROOM_CHAT_ID.to_string(), ChatRoom { members: HashSet::new(), history: Vec::new() });
        Self {
            tables: HashMap::new(),
            game_to_table: HashMap::new(),
            finished: Vec::new(),
            chats,
            ignored: HashMap::new(),
            presence_cache: HashMap::new(),
        }
    }
}

pub struct LobbyManager {
    sessions: Arc<SessionManager>,
    events: Arc<EventManager>,
    presence_db: SqlitePool,
    records_db: SqlitePool,
    stats_db: SqlitePool,
    state: Mutex<LobbyState>,
}

const PRESENCE_SCHEMA: &[&str] = &[
    "CREATE TABLE IF NOT EXISTS `web_presence` (`name` VARCHAR COLLATE NOCASE PRIMARY KEY, `status` VARCHAR, `updatedAt` BIGINT)",
];
const RECORDS_SCHEMA: &[&str] = &[
    "CREATE TABLE IF NOT EXISTS `table_record` (`id` INTEGER PRIMARY KEY AUTOINCREMENT, `tableId` VARCHAR, `name` VARCHAR, \
     `gameType` VARCHAR, `deckType` VARCHAR, `players` VARCHAR, `result` VARCHAR, `startTime` BIGINT, `endTime` BIGINT)",
];
const STATS_SCHEMA: &[&str] = &[
    "CREATE TABLE IF NOT EXISTS `user_stats` (`name` VARCHAR COLLATE NOCASE PRIMARY KEY, `matches` INTEGER DEFAULT 0, \
     `matchesQuit` INTEGER DEFAULT 0, `tourneys` INTEGER DEFAULT 0, `rating` INTEGER DEFAULT 1500)",
];

async fn open_pool(path: Option<&Path>, schema: &[&str]) -> anyhow::Result<SqlitePool> {
    let opts = match path {
        Some(p) => {
            if let Some(dir) = p.parent().filter(|d| !d.as_os_str().is_empty()) {
                std::fs::create_dir_all(dir)?;
            }
            SqliteConnectOptions::new().filename(p).create_if_missing(true).busy_timeout(Duration::from_secs(10))
        }
        None => SqliteConnectOptions::new().in_memory(true).shared_cache(false),
    };
    let pool = SqlitePoolOptions::new().max_connections(1).connect_with(opts).await?;
    for s in schema {
        sqlx::query(s).execute(&pool).await?;
    }
    Ok(pool)
}

impl LobbyManager {
    pub async fn open_dir(
        db_dir: Option<&Path>,
        sessions: Arc<SessionManager>,
        events: Arc<EventManager>,
    ) -> anyhow::Result<Arc<Self>> {
        let presence_db = open_pool(db_dir.map(|d| d.join("web_presence.db")).as_deref(), PRESENCE_SCHEMA).await?;
        let records_db = open_pool(db_dir.map(|d| d.join("table_record.db")).as_deref(), RECORDS_SCHEMA).await?;
        let stats_db = open_pool(db_dir.map(|d| d.join("user_stats.db")).as_deref(), STATS_SCHEMA).await?;
        Ok(Arc::new(Self { sessions, events, presence_db, records_db, stats_db, state: Mutex::new(LobbyState::new()) }))
    }

    pub async fn in_memory(sessions: Arc<SessionManager>, events: Arc<EventManager>) -> anyhow::Result<Arc<Self>> {
        Self::open_dir(None, sessions, events).await
    }

    pub fn handles(&self, method: &str) -> bool {
        METHODS.contains(&method)
    }

    pub fn table_count(&self) -> usize {
        self.state.lock().unwrap().tables.len()
    }

    /// Returns `(games_running, games_waiting)` across active lobby tables.
    pub fn game_counts(&self) -> (usize, usize) {
        let st = self.state.lock().unwrap();
        let mut running = 0usize;
        let mut waiting = 0usize;
        for table in st.tables.values() {
            if matches!(table.state.as_str(), "DUELING" | "SIDEBOARDING") {
                running += 1;
            } else if matches!(table.state.as_str(), "WAITING" | "READY_TO_START") {
                waiting += 1;
            }
        }
        (running, waiting)
    }

    pub fn active_tables(&self) -> Vec<Value> {
        self.state.lock().unwrap().tables.values().map(TableEntry::to_view).collect()
    }

    pub fn force_remove_table(&self, table_id: &str) -> bool {
        let mut st = self.state.lock().unwrap();
        if let Some(table) = st.tables.remove(table_id) {
            if let Some(gid) = table.game_id {
                st.game_to_table.remove(&gid);
            }
            st.chats.remove(&table.chat_id);
            return true;
        }
        false
    }

    /// Returns a snapshot of the active lobby table with `table_id`, if present.
    pub fn table_by_id(&self, table_id: &str) -> Option<TableEntry> {
        self.state.lock().unwrap().tables.get(table_id).cloned()
    }

    /// Returns `(table_id, game_id, player_id, table_name)` for every active table with a live
    /// game where `user` holds a non-AI seat.
    pub fn active_games_for_user(&self, user: &str) -> Vec<(String, String, String, String)> {
        let st = self.state.lock().unwrap();
        let mut out = Vec::new();
        for table in st.tables.values() {
            let Some(ref game_id) = table.game_id else {
                continue;
            };
            for seat in &table.seats {
                if !is_ai_player_type(&seat.player_type)
                    && seat.player_name.as_deref().is_some_and(|n| n.eq_ignore_ascii_case(user))
                {
                    let player_id = seat.player_id.clone().unwrap_or_default();
                    out.push((table.table_id.clone(), game_id.clone(), player_id, table.name.clone()));
                    break;
                }
            }
        }
        out
    }

    /// Returns true if an active lobby table with `table_id` exists.
    pub fn has_table(&self, table_id: &str) -> bool {
        self.state.lock().unwrap().tables.contains_key(table_id)
    }

    /// Returns a snapshot of the active lobby table currently hosting `game_id`.
    pub fn table_for_game(&self, game_id: &str) -> Option<TableEntry> {
        let st = self.state.lock().unwrap();
        let tid = st.game_to_table.get(game_id)?;
        st.tables.get(tid).cloned()
    }

    /// The ids of the games being played now.
    pub fn running_game_ids(&self) -> HashSet<String> {
        self.state.lock().unwrap().game_to_table.keys().cloned().collect()
    }

    /// Returns the usernames currently watching `game_id`, sorted.
    pub fn watchers_for_game(&self, game_id: &str) -> Vec<String> {
        let st = self.state.lock().unwrap();
        let Some(tid) = st.game_to_table.get(game_id) else {
            return Vec::new();
        };
        let Some(table) = st.tables.get(tid) else {
            return Vec::new();
        };
        let mut watchers: Vec<String> = table.watchers.iter().cloned().collect();
        watchers.sort();
        watchers
    }

    /// Returns `(table_options, all_seat_names, winner_name)` when `table_id` is in `SIDEBOARDING`,
    /// carries competitive options, and `leaver` holds a human seat.
    pub fn sideboarding_competitive_info(&self, table_id: &str, leaver: &str) -> Option<(Value, Vec<String>, String)> {
        let st = self.state.lock().unwrap();
        let table = st.tables.get(table_id)?;
        if table.state != "SIDEBOARDING" || !is_competitive_options(&table.options) {
            return None;
        }
        let is_seated_human = table.seats.iter().any(|s| {
            !is_ai_player_type(&s.player_type)
                && s.player_name.as_deref().is_some_and(|n| n.eq_ignore_ascii_case(leaver))
        });
        if !is_seated_human {
            return None;
        }
        let all_seat_names: Vec<String> = table.seats.iter().filter_map(|s| s.player_name.clone()).collect();
        let winner_name = all_seat_names.iter().find(|n| !n.eq_ignore_ascii_case(leaver)).cloned().unwrap_or_default();
        Some((table.options.clone(), all_seat_names, winner_name))
    }

    /// Removes the active lobby table for `game_id` cleanly (used by solo save-and-leave / fork / what-if).
    /// When `reset_presence` is true, resets human seats back to `"Connected"`; pass false when
    /// immediately replacing the game with a forked or what-if table.
    pub fn close_table_for_game(&self, game_id: &str, reset_presence: bool) -> Option<TableEntry> {
        let removed = {
            let mut st = self.state.lock().unwrap();
            let tid = st.game_to_table.remove(game_id)?;
            let table = st.tables.remove(&tid)?;
            for g in &table.games {
                st.game_to_table.remove(g);
            }
            st.chats.remove(&table.chat_id);
            table
        };
        if reset_presence {
            for seat in &removed.seats {
                if !is_ai_player_type(&seat.player_type) {
                    if let Some(name) = seat.player_name.as_deref() {
                        self.sessions.set_user_playing(name, "Connected", "");
                    }
                }
            }
        }
        Some(removed)
    }

    /// Resets every AI seat on `table_id` to its immutable Game 1 `base_deck` snapshot and passes
    /// `(seat_index, base_deck, table_options)` to `f` so callers (such as `LadderManager`) can
    /// apply Bo3 sideboarding cleanly before Game 2 and Game 3 without compounding previous swaps.
    /// Returns the number of AI seats whose deck was updated.
    pub fn reset_and_update_ai_decks<F>(&self, table_id: &str, mut f: F) -> usize
    where
        F: FnMut(usize, &Value, &Value) -> Option<Value>,
    {
        let mut st = self.state.lock().unwrap();
        let Some(table) = st.tables.get_mut(table_id) else {
            return 0;
        };
        let options = &table.options;
        let mut updated = 0usize;
        for seat in &mut table.seats {
            if !is_ai_player_type(&seat.player_type) {
                continue;
            }
            if seat.base_deck.is_none() {
                seat.base_deck = seat.deck.clone();
            }
            if let Some(base) = seat.base_deck.as_ref() {
                // Always reset back to the clean Game 1 base deck first.
                seat.deck = Some(base.clone());
                if let Some(boarded) = f(seat.index, base, options) {
                    seat.deck = Some(boarded);
                    updated += 1;
                }
            }
        }
        updated
    }

    /// Creates a real lobby table with pre-seated players and immediately launches the match,
    /// emitting `HOST_GAME` and `START_GAME` to every human seat. Returns `(table_id, game_id)`.
    pub fn create_and_start_match(
        &self,
        owner: &str,
        name: &str,
        game_type: &str,
        deck_type: &str,
        options: Value,
        seats: Vec<SeatLaunch>,
    ) -> Result<(String, String), String> {
        if self.sessions.is_maintenance_active() {
            return Err("Maintenance is scheduled; new tables are paused".into());
        }
        if seats.len() < 2 {
            return Err("At least two seats are required to start a match".into());
        }
        let table_id = uuid::Uuid::new_v4().to_string();
        let chat_id = uuid::Uuid::new_v4().to_string();
        let wins_needed = options.get("winsNeeded").and_then(Value::as_u64).unwrap_or(1).clamp(1, 5) as usize;
        let room_id =
            options.get("roomId").and_then(Value::as_str).filter(|s| !s.is_empty()).unwrap_or(MAIN_ROOM_ID).to_string();
        let mut members = HashSet::new();
        let table_seats: Vec<TableSeat> = seats
            .into_iter()
            .enumerate()
            .map(|(index, s)| {
                let pt = normalize_player_type(&s.player_type);
                if !is_ai_player_type(&pt) {
                    members.insert(s.name.clone());
                }
                TableSeat {
                    index,
                    player_name: Some(s.name),
                    player_type: pt,
                    skill: s.skill.clamp(1, 10),
                    base_deck: Some(s.deck.clone()),
                    deck: Some(s.deck),
                    player_id: None,
                    wins: 0,
                    time_left_secs: None,
                    game1_pool: None,
                }
            })
            .collect();
        let entry = TableEntry {
            table_id: table_id.clone(),
            room_id,
            chat_id: chat_id.clone(),
            name: if name.trim().is_empty() { "Match".into() } else { name.to_string() },
            owner: owner.to_string(),
            game_type: game_type.to_string(),
            deck_type: deck_type.to_string(),
            state: "READY_TO_START".into(),
            password: String::new(),
            match_id: None,
            game_id: None,
            games: Vec::new(),
            wins_needed,
            chooser: None,
            pending_sideboard: HashSet::new(),
            created_at: now_ms(),
            options,
            seats: table_seats,
            saved_decks: HashMap::new(),
            watchers: HashSet::new(),
        };
        {
            let mut st = self.state.lock().unwrap();
            st.tables.insert(table_id.clone(), entry);
            st.chats.insert(chat_id, ChatRoom { members, history: Vec::new() });
        }
        match self.launch_table_game_inner(&table_id, None) {
            Ok(game_id) => Ok((table_id, game_id)),
            Err(outcome) => {
                self.force_remove_table(&table_id);
                match outcome {
                    Outcome::Error { message, .. } => Err(message),
                    _ => Err("Could not start match".into()),
                }
            }
        }
    }

    /// Records the end of a hosted game on its lobby table, emits `END_GAME_INFO` to players and
    /// watchers, and for best-of-N matches (`winsNeeded > 1`) keeps the table alive in `SIDEBOARDING`
    /// (or `READY_TO_START` for AI-only tables) until a seat reaches `winsNeeded` or quits the match.
    pub async fn record_game_result(
        &self,
        game_id: &str,
        winner: Option<&str>,
        reason: &str,
        turns: u32,
        time_left: Option<&Value>,
        extra_watchers: &[String],
    ) -> Option<MatchEndOutcome> {
        self.record_game_result_with_summary(game_id, winner, reason, turns, time_left, extra_watchers, None).await
    }

    /// Same as `record_game_result`, enriched with optional host `summary` metadata (e.g. Horde challenge win).
    #[allow(clippy::too_many_arguments)]
    pub async fn record_game_result_with_summary(
        &self,
        game_id: &str,
        winner: Option<&str>,
        reason: &str,
        turns: u32,
        time_left: Option<&Value>,
        extra_watchers: &[String],
        summary: Option<&Value>,
    ) -> Option<MatchEndOutcome> {
        let winner_trimmed = winner.map(str::trim).filter(|s| !s.is_empty());
        let challenge_won = summary.and_then(|s| s.get("challengeWon")).and_then(Value::as_bool).unwrap_or(false);
        let player_died = summary.and_then(|s| s.get("playerDied")).and_then(Value::as_bool).unwrap_or(false);
        let horde_turns = summary.and_then(|s| s.get("hordeTurns")).and_then(Value::as_u64);
        let horde_goal = summary.and_then(|s| s.get("hordeGoal")).and_then(Value::as_u64);
        let now = now_ms();

        let (outcome, end_pushes, sideboard_pushes, players_to_persist, finished_match) = {
            let mut st = self.state.lock().unwrap();
            let tid = st.game_to_table.remove(game_id)?;
            let table = st.tables.get_mut(&tid)?;

            let quit_match = quits_match(reason);
            let mut winning_seat_idx: Option<usize> = None;
            if let Some(w) = winner_trimmed {
                if let Some(idx) =
                    table.seats.iter().position(|s| s.player_name.as_deref().is_some_and(|n| n.eq_ignore_ascii_case(w)))
                {
                    table.seats[idx].wins += 1;
                    winning_seat_idx = Some(idx);
                }
            }
            if let Some(map) = time_left.and_then(Value::as_object) {
                for seat in &mut table.seats {
                    if let Some(pid) = seat.player_id.as_deref() {
                        if let Some(secs) = map.get(pid).and_then(Value::as_u64).and_then(|v| u32::try_from(v).ok()) {
                            seat.time_left_secs = Some(secs);
                        }
                    }
                }
            }
            if !quit_match && table.seats.len() == 2 {
                if let Some(w_idx) = winning_seat_idx {
                    let loser_idx = 1 - w_idx;
                    table.chooser = table.seats[loser_idx].player_id.clone();
                }
            }

            let match_over =
                quit_match || table.wins_needed <= 1 || table.seats.iter().any(|s| s.wins >= table.wins_needed);

            let match_winner: Option<String> = if let Some(s) = table.seats.iter().find(|s| s.wins >= table.wins_needed)
            {
                s.player_name.clone()
            } else if quit_match {
                winner_trimmed.map(str::to_string)
            } else {
                None
            };

            let players: Vec<String> = table.seats.iter().filter_map(|s| s.player_name.clone()).collect();
            let players_str = players.join(", ");
            let score_str = if table.wins_needed > 1 && table.seats.len() == 2 {
                let w_wins = winning_seat_idx.map(|i| table.seats[i].wins).unwrap_or(table.seats[0].wins);
                let l_wins = winning_seat_idx.map(|i| table.seats[1 - i].wins).unwrap_or(table.seats[1].wins);
                format!("{w_wins}-{l_wins}, ")
            } else {
                String::new()
            };
            let result_str = match match_winner.as_deref().or(winner_trimmed) {
                Some(w) if !w.is_empty() => format!("{w} won ({score_str}{reason})"),
                _ => reason.to_string(),
            };

            let rated = table.options.get("rated").and_then(Value::as_bool).unwrap_or(false);
            let limited = table.options.get("limited").and_then(Value::as_bool).unwrap_or(false);
            let games_list = if table.games.is_empty() { vec![game_id.to_string()] } else { table.games.clone() };
            let match_view_json = json!({
                "matchId": table.table_id,
                "tableId": table.table_id,
                "matchName": table.name,
                "gameType": table.game_type,
                "deckType": table.deck_type,
                "players": players_str,
                "result": result_str,
                "games": games_list,
                "isTournament": false,
                "rated": rated,
                "replayAvailable": false,
                "startTime": table.created_at,
                "endTime": if match_over { json!(now) } else { Value::Null },
            });

            let players_json: Vec<Value> = table
                .seats
                .iter()
                .map(|s| {
                    let pid = s.player_id.clone().unwrap_or_else(|| format!("seat-{}", s.index));
                    json!({
                        "playerId": pid,
                        "name": s.player_name.as_deref().unwrap_or(""),
                        "wins": s.wins,
                        "winsNeeded": table.wins_needed,
                    })
                })
                .collect();

            let mut end_pushes: Vec<(String, Value)> = Vec::new();
            for (idx, seat) in table.seats.iter().enumerate() {
                if is_ai_player_type(&seat.player_type) {
                    continue;
                }
                let Some(seat_name) = seat.player_name.as_deref() else { continue };
                let seat_won = winner_trimmed.is_some_and(|w| w.eq_ignore_ascii_case(seat_name)) || challenge_won;
                let start_error = reason.strip_prefix("error: ");
                let game_info = if let Some(err) = start_error {
                    format!("The game could not start: {err}")
                } else if challenge_won && seat_won {
                    match (horde_turns, horde_goal) {
                        (Some(ht), Some(hg)) if player_died && hg > 0 => {
                            format!("Challenge Victory! You survived {ht} of the horde's turns (goal: {hg}).")
                        }
                        (Some(ht), _) => format!("Challenge Victory! You survived {ht} of the horde's turns."),
                        _ => "Challenge Victory!".to_string(),
                    }
                } else if seat_won {
                    format!("You won the game on turn {turns}.")
                } else if winner_trimmed.is_some() {
                    format!("You lost the game on turn {turns}.")
                } else {
                    format!("Game is a draw on Turn {turns}.")
                };
                let match_info = if start_error.is_some() {
                    "Match aborted.".to_string()
                } else if challenge_won && seat_won {
                    "Challenge Victory!".to_string()
                } else if match_over {
                    match match_winner.as_deref() {
                        Some(mw) if mw.eq_ignore_ascii_case(seat_name) => "You won the match!".to_string(),
                        Some(mw) => format!("{mw} won the match!"),
                        None => "Match ended in a draw.".to_string(),
                    }
                } else {
                    let left = table.wins_needed.saturating_sub(seat.wins);
                    if left == 1 {
                        "You need one more win to win the match.".to_string()
                    } else {
                        format!("You need {left} more wins to win the match.")
                    }
                };
                let additional_info = if let Some(err) = start_error {
                    format!("The game could not start: {err}")
                } else if reason == "timed out" {
                    if !seat_won && winner_trimmed.is_some() {
                        "You run out of time. ".to_string()
                    } else {
                        "Opponent runs out of time. ".to_string()
                    }
                } else if reason == "quit" || reason.starts_with("quit,") {
                    if !seat_won && winner_trimmed.is_some() {
                        "You have quit the match. ".to_string()
                    } else {
                        "Opponent has quit the match. ".to_string()
                    }
                } else {
                    String::new()
                };
                let loses =
                    table.seats.iter().enumerate().filter(|(i, _)| *i != idx).map(|(_, s)| s.wins).max().unwrap_or(0);
                let mut opponent_decks = serde_json::Map::new();
                for (oi, other) in table.seats.iter().enumerate() {
                    if oi != idx && is_ai_player_type(&other.player_type) {
                        if let Some(oname) = other.player_name.as_deref() {
                            if let Some(dname) =
                                other.deck.as_ref().and_then(|d| d.get("name")).and_then(Value::as_str).map(str::trim)
                            {
                                if !dname.is_empty() {
                                    opponent_decks.insert(oname.to_string(), json!(dname));
                                }
                            }
                        }
                    }
                }
                let client_player = players_json[idx].clone();
                let mut view = json!({
                    "startTime": table.created_at,
                    "endTime": if match_over { json!(now) } else { Value::Null },
                    "gameInfo": game_info,
                    "matchInfo": match_info,
                    "additionalInfo": additional_info,
                    "won": seat_won,
                    "wins": seat.wins,
                    "loses": loses,
                    "winsNeeded": table.wins_needed,
                    "clientPlayer": client_player,
                    "players": players_json,
                    "opponentDecks": opponent_decks,
                    "matchView": match_view_json,
                });
                if challenge_won {
                    view["challengeWon"] = json!(true);
                }
                if let Some(ht) = horde_turns {
                    view["hordeTurns"] = json!(ht);
                    view["playerDied"] = json!(player_died);
                }
                if let Some(hg) = horde_goal {
                    view["hordeGoal"] = json!(hg);
                }
                end_pushes.push((
                    seat_name.to_string(),
                    json!({
                        "method": "END_GAME_INFO",
                        "objectId": game_id,
                        "data": view,
                    }),
                ));
            }

            let mut all_watchers: HashSet<String> = table.watchers.clone();
            for w in extra_watchers {
                all_watchers.insert(w.clone());
            }
            for watcher in all_watchers {
                if table
                    .seats
                    .iter()
                    .any(|s| s.player_name.as_deref().is_some_and(|n| n.eq_ignore_ascii_case(&watcher)))
                {
                    continue;
                }
                let game_info = match winner_trimmed {
                    Some(w) => format!("Player {w} won the game on turn {turns}."),
                    None => format!("Game is a draw on Turn {turns}."),
                };
                let match_info = if match_over {
                    match match_winner.as_deref() {
                        Some(mw) => format!("{mw} won the match!"),
                        None => "Match ended in a draw.".to_string(),
                    }
                } else {
                    "Next game starting soon.".to_string()
                };
                let view = json!({
                    "startTime": table.created_at,
                    "endTime": if match_over { json!(now) } else { Value::Null },
                    "gameInfo": game_info,
                    "matchInfo": match_info,
                    "additionalInfo": "",
                    "won": false,
                    "wins": 0,
                    "loses": 0,
                    "winsNeeded": table.wins_needed,
                    "clientPlayer": Value::Null,
                    "players": players_json,
                    "opponentDecks": {},
                    "matchView": match_view_json,
                });
                end_pushes.push((
                    watcher,
                    json!({
                        "method": "END_GAME_INFO",
                        "objectId": game_id,
                        "data": view,
                    }),
                ));
            }

            let seat_scores: Vec<SeatScore> = table
                .seats
                .iter()
                .filter_map(|s| {
                    Some(SeatScore {
                        player_name: s.player_name.clone()?,
                        human: !is_ai_player_type(&s.player_type),
                        wins: s.wins,
                    })
                })
                .collect();

            let match_id_saved = table.match_id.clone();
            let options_saved = table.options.clone();
            let table_name_saved = table.name.clone();
            let game_type_saved = table.game_type.clone();
            let deck_type_saved = table.deck_type.clone();
            let wins_needed_saved = table.wins_needed;

            let mut sideboard_pushes: Vec<(String, Value)> = Vec::new();
            let finished_match = if match_over {
                let table = st.tables.remove(&tid).expect("table present");
                st.chats.remove(&table.chat_id);
                let fm = FinishedMatch {
                    table_id: table.table_id.clone(),
                    name: table.name.clone(),
                    game_type: table.game_type.clone(),
                    deck_type: table.deck_type.clone(),
                    players: players_str,
                    result: result_str,
                    games: games_list,
                    start_time: table.created_at,
                    end_time: now,
                };
                st.finished.insert(0, fm.clone());
                if st.finished.len() > 200 {
                    st.finished.truncate(200);
                }
                Some(fm)
            } else {
                table.game_id = None;
                table.pending_sideboard.clear();
                for seat in &table.seats {
                    if !is_ai_player_type(&seat.player_type) {
                        if let Some(name) = seat.player_name.as_deref() {
                            table.pending_sideboard.insert(name.to_lowercase());
                            let deck_val = deck_lists_to_deck_view(
                                seat.deck.as_ref().unwrap_or(&json!({"cards": [], "sideboard": []})),
                            );
                            sideboard_pushes.push((
                                name.to_string(),
                                json!({
                                    "method": "SIDEBOARD",
                                    "objectId": table.table_id,
                                    "data": {
                                        "currentTableId": table.table_id,
                                        "deck": deck_val,
                                        "time": 180,
                                        "flag": limited,
                                    }
                                }),
                            ));
                        }
                    }
                }
                table.state =
                    if table.pending_sideboard.is_empty() { "READY_TO_START".into() } else { "SIDEBOARDING".into() };
                None
            };

            let outcome = MatchEndOutcome {
                table_id: tid,
                match_id: match_id_saved,
                table_name: table_name_saved,
                game_type: game_type_saved,
                deck_type: deck_type_saved,
                options: options_saved,
                seats: seat_scores,
                wins_needed: wins_needed_saved,
                match_over,
                match_winner,
                finished: finished_match.clone(),
            };
            (outcome, end_pushes, sideboard_pushes, if match_over { players } else { Vec::new() }, finished_match)
        };

        for (recipient, event) in end_pushes {
            self.sessions.push_to_user(&recipient, event);
        }
        for (recipient, event) in sideboard_pushes {
            self.sessions.push_to_user(&recipient, event);
        }

        if let Some(fm) = finished_match {
            let _ = sqlx::query(
                "INSERT INTO `table_record` (`tableId`, `name`, `gameType`, `deckType`, `players`, `result`, `startTime`, `endTime`) \
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(&fm.table_id)
            .bind(&fm.name)
            .bind(&fm.game_type)
            .bind(&fm.deck_type)
            .bind(&fm.players)
            .bind(&fm.result)
            .bind(fm.start_time)
            .bind(fm.end_time)
            .execute(&self.records_db)
            .await;
            for p in &players_to_persist {
                let _ = sqlx::query(
                    "INSERT INTO `user_stats` (`name`, `matches`) VALUES (?, 1) \
                     ON CONFLICT(`name`) DO UPDATE SET `matches` = `matches` + 1",
                )
                .bind(p)
                .execute(&self.stats_db)
                .await;
                self.sessions.set_user_playing(p, "Connected", "");
            }
        }
        Some(outcome)
    }

    pub async fn record_finished_match(
        &self,
        game_id: &str,
        winner: Option<&str>,
        reason: &str,
    ) -> Option<FinishedMatch> {
        self.record_game_result(game_id, winner, reason, 0, None, &[]).await.and_then(|o| o.finished)
    }

    pub async fn call(&self, caller: &Caller, request: &Request) -> Outcome {
        let p = &request.params;
        match request.method.as_str() {
            "roomGetUsers" => self.rpc_room_get_users(caller).await,
            "presenceGet" => self.rpc_presence_get(caller).await,
            "presenceSet" => self.rpc_presence_set(caller, p).await,
            "playerDirectory" => self.rpc_player_directory(caller, p).await,
            "roomGetAllTables" => self.rpc_room_get_all_tables(),
            "roomGetTableById" => self.rpc_room_get_table_by_id(p),
            "roomGetFinishedMatches" => self.rpc_room_get_finished_matches().await,
            "roomCreateTable" => self.rpc_room_create_table(caller, p),
            "roomJoinTable" => self.rpc_room_join_table(caller, p),
            "roomLeaveTableOrTournament" => self.rpc_room_leave_table(caller, p).await,
            "roomWatchTable" => self.rpc_room_watch_table(caller, p),
            "matchStart" => self.rpc_match_start(caller, p),
            "tableSwapSeats" => self.rpc_table_swap_seats(caller, p),
            "tableRemove" => self.rpc_table_remove(caller, p),
            "tableIsOwner" => self.rpc_table_is_owner(caller, p),
            "deckSubmit" | "submitDeck" => self.rpc_deck_submit(caller, p),
            "deckSave" => self.rpc_deck_save(caller, p),
            "chatJoin" => self.rpc_chat_join(caller, p),
            "chatLeave" => self.rpc_chat_leave(caller, p),
            "chatSendMessage" => self.rpc_chat_send_message(caller, p),
            "chatSetIgnored" => self.rpc_chat_set_ignored(caller, p),
            "chatFindByGame" => self.rpc_chat_find_by_game(p),
            "chatFindByTable" => self.rpc_chat_find_by_table(p),
            "chatFindByTournament" => self.rpc_chat_find_by_tournament(p),
            "chatFindByRoom" => Outcome::Result(Value::String(MAIN_ROOM_CHAT_ID.to_string())),
            _ => Outcome::error(METHOD_NOT_FOUND, "Unknown lobby method"),
        }
    }

    async fn presence_of(&self, user: &str) -> String {
        if let Some(st) = self.state.lock().unwrap().presence_cache.get(&user.to_lowercase()).cloned() {
            return st;
        }
        let st: String = sqlx::query_scalar("SELECT `status` FROM `web_presence` WHERE `name` = ?")
            .bind(user)
            .fetch_optional(&self.presence_db)
            .await
            .ok()
            .flatten()
            .unwrap_or_else(|| "online".into());
        self.state.lock().unwrap().presence_cache.insert(user.to_lowercase(), st.clone());
        st
    }

    async fn rpc_room_get_users(&self, caller: &Caller) -> Outcome {
        let viewer = caller.user.as_deref();
        let is_staff = self.sessions.staff_role_of(caller).await.is_some();
        let sessions = self.sessions.online_sessions();
        let mut users_view = Vec::new();
        for s in &sessions {
            if s.admin {
                continue;
            }
            let status = self.presence_of(&s.user_name).await;
            if status == "hidden" && !is_staff && viewer.is_none_or(|v| !v.eq_ignore_ascii_case(&s.user_name)) {
                continue;
            }
            users_view.push(json!({
                "userName": s.user_name,
                "status": status,
                "infoGames": s.playing,
                "infoPing": "",
                "matchHistory": "",
                "matchQuitRatio": 0,
                "tourneyHistory": "",
                "tourneyQuitRatio": 0,
                "generalRating": 1500,
                "constructedRating": 1500,
                "limitedRating": 1500,
                "flagName": "world",
                "avatarId": 0,
            }));
        }
        let active_tables = self.table_count();
        Outcome::Result(json!([{
            "usersView": users_view,
            "numberActiveGames": active_tables,
            "numberGameThreads": active_tables,
            "numberMaxGames": 64,
        }]))
    }

    async fn rpc_presence_get(&self, caller: &Caller) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let status = self.presence_of(user).await;
        Outcome::Result(json!({"status": status}))
    }

    async fn rpc_presence_set(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let status = params.first().and_then(Value::as_str).unwrap_or("").trim().to_lowercase();
        if !matches!(status.as_str(), "online" | "hidden" | "looking") {
            return Outcome::error(INVALID_PARAMS, "The status is online, hidden or looking");
        }
        if let Err(e) =
            sqlx::query("INSERT OR REPLACE INTO `web_presence` (`name`, `status`, `updatedAt`) VALUES (?, ?, ?)")
                .bind(user)
                .bind(&status)
                .bind(now_ms())
                .execute(&self.presence_db)
                .await
        {
            warn!("presenceSet failed: {e}");
            return Outcome::error(INTERNAL_ERROR, "Could not store presence");
        }
        self.state.lock().unwrap().presence_cache.insert(user.to_lowercase(), status.clone());
        Outcome::Result(json!({"status": status}))
    }

    async fn rpc_player_directory(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let Some(viewer) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let directory_on = self.sessions.setting_value("directory").await.unwrap_or_else(|| "on".into()) != "off";
        let enabled = self.sessions.accounts_enabled() && directory_on;
        let offset = params.get(1).and_then(Value::as_i64).unwrap_or(0).max(0) as usize;
        if !enabled {
            return Outcome::Result(json!({
                "enabled": false,
                "total": 0,
                "offset": offset,
                "pageSize": 50,
                "players": [],
            }));
        }
        let query = params.first().and_then(Value::as_str).unwrap_or("").trim().to_lowercase();
        let is_staff = self.sessions.staff_role_of(caller).await.is_some();

        let mut players = Vec::new();
        for s in self.sessions.online_sessions() {
            if s.admin {
                continue;
            }
            if !query.is_empty() && !s.user_name.to_lowercase().contains(&query) {
                continue;
            }
            let st = self.presence_of(&s.user_name).await;
            if st == "hidden" && !is_staff && !viewer.eq_ignore_ascii_case(&s.user_name) {
                continue;
            }
            players.push(json!({
                "name": s.user_name,
                "online": true,
                "status": st,
                "level": 1,
            }));
        }
        players.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
        let total = players.len();
        let page: Vec<Value> = players.into_iter().skip(offset).take(50).collect();
        Outcome::Result(json!({
            "enabled": true,
            "total": total,
            "offset": offset,
            "pageSize": 50,
            "players": page,
        }))
    }

    fn rpc_room_get_all_tables(&self) -> Outcome {
        let mut list = self.active_tables();
        // Include open tournaments from EventManager
        if let Some(tourneys) = self.events.list_tables().as_array() {
            list.extend(tourneys.iter().cloned());
        }
        Outcome::Result(Value::Array(list))
    }

    fn rpc_room_get_table_by_id(&self, params: &[Value]) -> Outcome {
        let tid = params.get(1).and_then(Value::as_str).unwrap_or("");
        let st = self.state.lock().unwrap();
        match st.tables.get(tid) {
            Some(t) => Outcome::Result(t.to_view()),
            None => Outcome::Result(Value::Null),
        }
    }

    async fn rpc_room_get_finished_matches(&self) -> Outcome {
        let mem: Vec<Value> = self.state.lock().unwrap().finished.iter().take(50).map(FinishedMatch::to_view).collect();
        if !mem.is_empty() {
            return Outcome::Result(Value::Array(mem));
        }
        let rows = sqlx::query(
            "SELECT `tableId`, `name`, `gameType`, `deckType`, `players`, `result`, `startTime`, `endTime` \
             FROM `table_record` ORDER BY `endTime` DESC LIMIT 50",
        )
        .fetch_all(&self.records_db)
        .await
        .unwrap_or_default();
        let out: Vec<Value> = rows
            .iter()
            .map(|r| {
                let tid = r.try_get::<String, _>(0).unwrap_or_default();
                json!({
                    "matchId": tid,
                    "tableId": tid,
                    "matchName": r.try_get::<String, _>(1).unwrap_or_default(),
                    "gameType": r.try_get::<String, _>(2).unwrap_or_default(),
                    "deckType": r.try_get::<String, _>(3).unwrap_or_default(),
                    "players": r.try_get::<String, _>(4).unwrap_or_default(),
                    "result": r.try_get::<String, _>(5).unwrap_or_default(),
                    "games": [],
                    "isTournament": false,
                    "rated": false,
                    "replayAvailable": false,
                    "startTime": r.try_get::<i64, _>(6).unwrap_or(0),
                    "endTime": r.try_get::<i64, _>(7).unwrap_or(0),
                })
            })
            .collect();
        Outcome::Result(Value::Array(out))
    }

    fn rpc_room_create_table(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let Some(owner) = caller.user.clone() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        if self.sessions.is_maintenance_active() {
            return Outcome::error(INVALID_PARAMS, "Maintenance is scheduled; new tables are paused");
        }
        let room_id = params.get(1).and_then(Value::as_str).unwrap_or(MAIN_ROOM_ID).to_string();
        let options = sanitize_create_table_options(params.get(2));
        let name =
            options.get("name").and_then(Value::as_str).filter(|s| !s.trim().is_empty()).unwrap_or("Match").to_string();
        let game_type = options.get("gameType").and_then(Value::as_str).unwrap_or("Two Player Duel").to_string();
        let deck_type = options.get("deckType").and_then(Value::as_str).unwrap_or("Constructed - Standard").to_string();
        let password = options.get("password").and_then(Value::as_str).unwrap_or("").to_string();
        let num_seats = options
            .get("playerTypes")
            .and_then(Value::as_array)
            .map(|a| a.len())
            .or_else(|| options.get("numPlayers").and_then(Value::as_u64).map(|n| n as usize))
            .unwrap_or_else(
                || if game_type.contains("Commander") || game_type.contains("Free For All") { 4 } else { 2 },
            )
            .clamp(2, 8);
        let player_types: Vec<String> = options
            .get("playerTypes")
            .and_then(Value::as_array)
            .map(|a| a.iter().map(|v| normalize_player_type(v.as_str().unwrap_or("HUMAN"))).collect())
            .unwrap_or_else(|| vec!["HUMAN".into(); num_seats]);

        let wins_needed = options.get("winsNeeded").and_then(Value::as_u64).unwrap_or(1).clamp(1, 5) as usize;
        let table_id = uuid::Uuid::new_v4().to_string();
        let chat_id = uuid::Uuid::new_v4().to_string();
        let seats = (0..num_seats)
            .map(|i| TableSeat {
                index: i,
                player_name: None,
                player_type: player_types.get(i).cloned().unwrap_or_else(|| "HUMAN".into()),
                skill: 6,
                deck: None,
                base_deck: None,
                player_id: None,
                wins: 0,
                time_left_secs: None,
                game1_pool: None,
            })
            .collect();
        let entry = TableEntry {
            table_id: table_id.clone(),
            room_id,
            chat_id: chat_id.clone(),
            name,
            owner,
            game_type,
            deck_type,
            state: "WAITING".into(),
            password,
            match_id: None,
            game_id: None,
            games: Vec::new(),
            wins_needed,
            chooser: None,
            pending_sideboard: HashSet::new(),
            created_at: now_ms(),
            options,
            seats,
            saved_decks: HashMap::new(),
            watchers: HashSet::new(),
        };
        let view = entry.to_view();
        let mut st = self.state.lock().unwrap();
        st.tables.insert(table_id, entry);
        st.chats.insert(chat_id, ChatRoom { members: HashSet::new(), history: Vec::new() });
        Outcome::Result(view)
    }

    fn rpc_room_join_table(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let Some(caller_user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let table_id = params.get(2).and_then(Value::as_str).unwrap_or("");
        let player_type = normalize_player_type(params.get(4).and_then(Value::as_str).unwrap_or("HUMAN"));
        let is_ai = is_ai_player_type(&player_type);
        if !is_ai && !player_type.eq_ignore_ascii_case("HUMAN") {
            return Outcome::error(INVALID_PARAMS, "Invalid player type");
        }
        let name = if is_ai {
            params.get(3).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).unwrap_or("Bot").to_string()
        } else {
            caller_user.to_string()
        };
        let skill = params.get(5).and_then(Value::as_i64).unwrap_or(6);
        let deck = params.get(6).cloned().unwrap_or_else(|| json!({}));
        let password = params.get(7).and_then(Value::as_str).unwrap_or("");

        let mut st = self.state.lock().unwrap();
        let Some(table) = st.tables.get_mut(table_id) else {
            return Outcome::error(INVALID_PARAMS, "Table not found");
        };
        if table.state != "WAITING" {
            return Outcome::error(INVALID_PARAMS, "Table already started");
        }
        if !table.password.is_empty() && table.password != password && !table.owner.eq_ignore_ascii_case(caller_user) {
            return Outcome::error(NOT_AUTHORIZED, "Wrong table password");
        }
        if is_ai && !table.owner.eq_ignore_ascii_case(caller_user) {
            return Outcome::error(NOT_AUTHORIZED, "Only the table owner can add AI players");
        }
        if !is_ai
            && table.seats.iter().any(|s| {
                !is_ai_player_type(&s.player_type)
                    && s.player_name.as_deref().is_some_and(|n| n.eq_ignore_ascii_case(&name))
            })
        {
            return Outcome::error(INVALID_PARAMS, "You are already seated at this table");
        }
        let seat_idx = table
            .seats
            .iter()
            .position(|s| s.player_name.is_none() && s.player_type == player_type)
            .or_else(|| {
                table.seats.iter().position(|s| s.player_name.is_none() && is_ai_player_type(&s.player_type) == is_ai)
            })
            .or_else(|| table.seats.iter().position(|s| s.player_name.is_none()));
        let Some(seat_idx) = seat_idx else {
            return Outcome::Result(Value::Bool(false));
        };
        let seat = &mut table.seats[seat_idx];
        seat.player_name = Some(name.clone());
        seat.player_type = player_type;
        seat.skill = skill;
        seat.base_deck = Some(deck.clone());
        seat.deck = Some(deck);
        if table.seats.iter().all(|s| s.player_name.is_some()) {
            table.state = "READY_TO_START".into();
        }
        let chat_id = table.chat_id.clone();
        if !is_ai {
            if let Some(chat) = st.chats.get_mut(&chat_id) {
                chat.members.insert(name);
            }
        }
        Outcome::Result(Value::Bool(true))
    }

    async fn rpc_room_leave_table(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let table_id = params.get(2).and_then(Value::as_str).unwrap_or("");
        let mut found = false;
        let mut finished_match: Option<FinishedMatch> = None;
        let mut players_to_clear: Vec<String> = Vec::new();
        {
            let mut st = self.state.lock().unwrap();
            if let Some(table) = st.tables.get_mut(table_id) {
                found = true;
                let other_humans = table.seats.iter().any(|s| {
                    !is_ai_player_type(&s.player_type)
                        && s.player_name.as_deref().is_some_and(|n| !n.eq_ignore_ascii_case(user))
                });
                if table.state == "SIDEBOARDING" || (table.state == "DUELING" && !other_humans) {
                    let was_seated = table
                        .seats
                        .iter()
                        .any(|s| s.player_name.as_deref().is_some_and(|n| n.eq_ignore_ascii_case(user)));
                    if was_seated {
                        let remaining_winner = table
                            .seats
                            .iter()
                            .filter_map(|s| s.player_name.as_deref())
                            .find(|n| !n.eq_ignore_ascii_case(user))
                            .map(str::to_string);
                        let players: Vec<String> = table.seats.iter().filter_map(|s| s.player_name.clone()).collect();
                        let players_str = players.join(", ");
                        let result_str = match remaining_winner.as_deref() {
                            Some(w) => format!("{w} won (quit)"),
                            None => "quit".to_string(),
                        };
                        let table = st.tables.remove(table_id).expect("table present");
                        if let Some(ref gid) = table.game_id {
                            st.game_to_table.remove(gid);
                        }
                        for g in &table.games {
                            st.game_to_table.remove(g);
                        }
                        st.chats.remove(&table.chat_id);
                        let fm = FinishedMatch {
                            table_id: table.table_id.clone(),
                            name: table.name.clone(),
                            game_type: table.game_type.clone(),
                            deck_type: table.deck_type.clone(),
                            players: players_str,
                            result: result_str,
                            games: table.games.clone(),
                            start_time: table.created_at,
                            end_time: now_ms(),
                        };
                        st.finished.insert(0, fm.clone());
                        if st.finished.len() > 200 {
                            st.finished.truncate(200);
                        }
                        finished_match = Some(fm);
                        players_to_clear = players;
                    }
                } else if table.state != "DUELING" {
                    for s in &mut table.seats {
                        if s.player_name.as_deref().is_some_and(|n| n.eq_ignore_ascii_case(user)) {
                            s.player_name = None;
                            s.deck = None;
                            s.base_deck = None;
                        }
                    }
                    if table.state == "READY_TO_START" {
                        table.state = "WAITING".into();
                    }
                }
            }
        }
        if let Some(fm) = finished_match {
            let _ = sqlx::query(
                "INSERT INTO `table_record` (`tableId`, `name`, `gameType`, `deckType`, `players`, `result`, `startTime`, `endTime`) \
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(&fm.table_id)
            .bind(&fm.name)
            .bind(&fm.game_type)
            .bind(&fm.deck_type)
            .bind(&fm.players)
            .bind(&fm.result)
            .bind(fm.start_time)
            .bind(fm.end_time)
            .execute(&self.records_db)
            .await;
            for p in &players_to_clear {
                let _ = sqlx::query(
                    "INSERT INTO `user_stats` (`name`, `matches`) VALUES (?, 1) \
                     ON CONFLICT(`name`) DO UPDATE SET `matches` = `matches` + 1",
                )
                .bind(p)
                .execute(&self.stats_db)
                .await;
                self.sessions.set_user_playing(p, "Connected", "");
            }
        }
        if !found {
            // Try tournament leave via EventManager
            let req = Request {
                id: None,
                method: "tournamentQuit".into(),
                params: vec![Value::String(table_id.to_string()), Value::String(String::new())],
            };
            let _ = self.events.call(caller, &req, None).await;
        }
        Outcome::Result(Value::Bool(true))
    }

    fn rpc_room_watch_table(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let table_id = params.get(2).and_then(Value::as_str).unwrap_or("");
        let password = params.get(3).and_then(Value::as_str).unwrap_or("");
        let mut st = self.state.lock().unwrap();
        let Some(table) = st.tables.get_mut(table_id) else {
            return Outcome::Result(Value::Bool(false));
        };
        let is_seated_or_owner = table.owner.eq_ignore_ascii_case(user)
            || table.seats.iter().any(|s| s.player_name.as_deref().is_some_and(|n| n.eq_ignore_ascii_case(user)));
        if !is_seated_or_owner && !caller.admin {
            if !table.options.get("spectatorsAllowed").and_then(Value::as_bool).unwrap_or(true) {
                return Outcome::error(NOT_AUTHORIZED, "Spectators are not allowed at this table");
            }
            if !table.password.is_empty() && table.password != password {
                return Outcome::error(NOT_AUTHORIZED, "Wrong table password");
            }
        }
        table.watchers.insert(user.to_string());
        if let Some(gid) = &table.game_id {
            self.sessions.push_to_user(
                user,
                json!({
                    "method": "WATCHGAME",
                    "objectId": gid,
                    "data": {"gameId": gid, "currentTableId": table_id},
                }),
            );
        }
        Outcome::Result(Value::Bool(true))
    }

    fn launch_table_game(&self, table_id: &str, owner_check: Option<&str>) -> Outcome {
        match self.launch_table_game_inner(table_id, owner_check) {
            Ok(_) => Outcome::Result(Value::Bool(true)),
            Err(err) => err,
        }
    }

    fn launch_table_game_inner(&self, table_id: &str, owner_check: Option<&str>) -> Result<String, Outcome> {
        let (game_id, host_event, humans, watchers, table_name) = {
            let mut st = self.state.lock().unwrap();
            let Some(table) = st.tables.get_mut(table_id) else {
                return Err(Outcome::error(INVALID_PARAMS, "Table not found"));
            };
            if let Some(user) = owner_check {
                if !table.owner.eq_ignore_ascii_case(user) {
                    return Err(Outcome::error(NOT_AUTHORIZED, "Only the table owner can start the match"));
                }
            }
            if !table.seats.iter().all(|s| s.player_name.is_some()) {
                return Err(Outcome::error(INVALID_PARAMS, "Not all seats are filled"));
            }
            let game_id = uuid::Uuid::new_v4().to_string();
            if table.match_id.is_none() {
                let match_id = table
                    .options
                    .get("matchId")
                    .or_else(|| table.options.get("tournamentMatchId"))
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
                table.match_id = Some(match_id);
            }
            table.game_id = Some(game_id.clone());
            table.games.push(game_id.clone());
            table.state = "DUELING".into();
            table.pending_sideboard.clear();

            let mut seats_json = Vec::new();
            let mut humans = Vec::new();
            let mut ai_skill: Option<i64> = None;
            let commander_format = is_commander_game_type(&table.game_type);
            let bot_looks = table.options.get("botLooks").cloned();
            for seat in &mut table.seats {
                if seat.base_deck.is_none() && seat.deck.is_some() {
                    seat.base_deck = seat.deck.clone();
                }
                let pname = seat.player_name.clone().unwrap_or_else(|| format!("Seat {}", seat.index + 1));
                let pid = seat.player_id.get_or_insert_with(|| uuid::Uuid::new_v4().to_string()).clone();
                let is_ai = is_ai_player_type(&seat.player_type);
                if !is_ai {
                    humans.push((pname.clone(), pid.clone()));
                } else if ai_skill.is_none() {
                    ai_skill = Some(seat.skill.clamp(1, 10));
                }
                let (deck_names, deck_printings) = extract_cards_and_printings(seat.deck.as_ref(), "cards");
                let (mut cmdr_names, mut cmdr_printings) =
                    extract_cards_and_printings(seat.deck.as_ref(), "commanders");
                let has_explicit_commanders = !cmdr_names.is_empty();
                let (raw_side_names, raw_side_printings) = extract_cards_and_printings(seat.deck.as_ref(), "sideboard");
                let mut side_names = Vec::new();
                let mut side_printings = Vec::new();
                for (card_name, printing) in raw_side_names.into_iter().zip(raw_side_printings) {
                    if !has_explicit_commanders && commander_format && !is_companion_card(&card_name) {
                        cmdr_names.push(card_name);
                        cmdr_printings.push(printing);
                    } else {
                        side_names.push(card_name);
                        side_printings.push(printing);
                    }
                }
                if table.games.len() == 1 {
                    seat.game1_pool = Some(deck_multiset(&deck_names, &side_names, &cmdr_names, false));
                }
                let mut seat_obj = json!({
                    "playerId": pid,
                    "name": pname,
                    "human": !is_ai,
                    "deck": deck_names,
                    "printings": deck_printings,
                    "commanders": cmdr_names,
                    "commanderPrintings": cmdr_printings,
                    "sideboard": side_names,
                    "sideboardPrintings": side_printings,
                });
                if let Some(secs) = seat.time_left_secs {
                    seat_obj["priorityTimeLeft"] = json!(secs);
                }
                if !is_ai {
                    seat_obj["userData"] = self.sessions.user_data_of(&pname);
                } else if let Some(looks) = bot_looks.as_ref() {
                    let bot_ud = looks
                        .as_object()
                        .and_then(|m| m.get(&pname))
                        .or_else(|| looks.as_array().and_then(|a| a.get(seat.index)));
                    if let Some(ud) = bot_ud.filter(|v| v.is_object()) {
                        seat_obj["userData"] = ud.clone();
                    }
                }
                seats_json.push(seat_obj);
            }
            let opts = &table.options;
            let seed = opts
                .get("seed")
                .and_then(Value::as_i64)
                .map(|s| s.wrapping_add((table.games.len().saturating_sub(1)) as i64))
                .unwrap_or_else(|| ((now_ms() as u64) ^ 0x517cc1b727220a95) as i64);
            let starting_life = if opts.get("customStartLifeEnabled").and_then(Value::as_bool) == Some(true) {
                opts.get("customStartLife").and_then(Value::as_i64)
            } else {
                None
            }
            .or_else(|| opts.get("startingLife").and_then(Value::as_i64))
            .unwrap_or_else(|| default_starting_life(&table.game_type, &table.deck_type));
            let free_mulligans = opts.get("freeMulligans").and_then(Value::as_u64).unwrap_or(0);
            let rollback_turns = opts
                .get("rollbackTurnsAllowed")
                .and_then(Value::as_bool)
                .or_else(|| opts.get("rollbackTurns").and_then(Value::as_bool))
                .unwrap_or(true);
            let start_hand_size = if opts.get("customStartHandSizeEnabled").and_then(Value::as_bool) == Some(true) {
                opts.get("customStartHandSize").and_then(Value::as_u64)
            } else {
                None
            }
            .or_else(|| opts.get("startHandSize").and_then(Value::as_u64))
            .unwrap_or(7);
            let mulligan_kind = parse_mulligan_kind(
                opts.get("mulliganType").or_else(|| opts.get("mulliganKind")).and_then(Value::as_str),
                &table.deck_type,
            );
            let priority_time = opts
                .get("matchTimeLimit")
                .and_then(Value::as_str)
                .map(parse_match_time_limit)
                .or_else(|| opts.get("priorityTime").and_then(Value::as_u64))
                .unwrap_or(0);
            let buffer_time = opts
                .get("matchBufferTime")
                .and_then(Value::as_str)
                .map(parse_match_buffer_time)
                .or_else(|| opts.get("bufferTime").and_then(Value::as_u64))
                .unwrap_or(0);
            let mut host_data = json!({
                "token": uuid::Uuid::new_v4().to_string(),
                "seed": seed,
                "tableId": table.table_id,
                "gameType": table.game_type,
                "seats": seats_json,
                "startingLife": starting_life,
                "freeMulligans": free_mulligans,
                "rollbackTurns": rollback_turns,
                "startHandSize": start_hand_size,
                "mulliganKind": mulligan_kind,
                "priorityTime": priority_time,
                "bufferTime": buffer_time,
            });
            if let Some(chooser) = table.chooser.as_deref() {
                host_data["chooser"] = json!(chooser);
            }
            if let Some(mid) = table.match_id.as_deref() {
                host_data["matchId"] = json!(mid);
            }
            if let Some(tid) = opts.get("tournamentId").and_then(Value::as_str).filter(|s| !s.is_empty()) {
                host_data["tournamentId"] = json!(tid);
            }
            if opts.get("lines").and_then(Value::as_bool).unwrap_or(humans.len() == 1) {
                host_data["lines"] = json!(true);
            }
            if let Some(skill) = ai_skill.or_else(|| opts.get("aiSkill").and_then(Value::as_i64)) {
                host_data["aiSkill"] = json!(skill);
            }
            if let Some(local_ai) = opts.get("localAi").filter(|v| v.is_object()) {
                let mut local_ai = local_ai.clone();
                local_ai["ownerUser"] = json!(table.owner);
                host_data["localAi"] = local_ai;
            }
            if let Some(attack_option) = opts.get("attackOption").and_then(Value::as_str).filter(|s| !s.is_empty()) {
                host_data["attackOption"] = json!(attack_option);
            }
            if table.seats.len() > 2 && humans.len() < table.seats.len() {
                host_data["endsWhenHumansOut"] = json!(true);
            }
            let per_player_emblems = extract_card_names(Some(opts), "perPlayerEmblemCards");
            if !per_player_emblems.is_empty() {
                host_data["perPlayerEmblems"] = json!(per_player_emblems);
            }
            let global_emblems = extract_card_names(Some(opts), "globalEmblemCards");
            if !global_emblems.is_empty() {
                host_data["globalEmblems"] = json!(global_emblems);
            }
            if let Some(setup) = opts.get("setup").filter(|v| v.is_object()) {
                host_data["setup"] = setup.clone();
            }
            if let Some(prelude) = opts.get("prelude").filter(|v| v.is_object()) {
                host_data["prelude"] = prelude.clone();
            }
            if let Some(career) = opts.get("career").filter(|v| v.is_object()) {
                host_data["career"] = career.clone();
            }
            if let Some(ally_teams) = opts.get("allyTeams").filter(|v| v.is_array()) {
                host_data["allyTeams"] = ally_teams.clone();
            }
            for key in ["aiPin", "aiPlaybook", "botPacing"] {
                if let Some(val) = opts.get(key).and_then(Value::as_str).filter(|s| !s.is_empty()) {
                    host_data[key] = json!(val);
                }
            }
            for (key, default_reason) in [
                ("noAdvice", "Hints are not allowed in this game."),
                ("noPractice", "Practice tools are not allowed in this game."),
            ] {
                if let Some(val) = opts.get(key) {
                    if let Some(s) = val.as_str().filter(|s| !s.is_empty()) {
                        host_data[key] = json!(s);
                    } else if val.as_bool() == Some(true) {
                        host_data[key] = json!(default_reason);
                    }
                }
            }
            for key in ["smartConcede", "botEmotes"] {
                if let Some(flag) = opts.get(key).and_then(Value::as_bool) {
                    host_data[key] = json!(flag);
                }
            }
            if let Some(hints_left) = opts.get("hintsLeft").and_then(Value::as_u64) {
                host_data["hintsLeft"] = json!(hints_left);
            }
            let host_event = json!({
                "method": "HOST_GAME",
                "objectId": game_id,
                "data": host_data,
            });
            let tname = table.name.clone();
            let tid_owned = table.table_id.clone();
            let watchers: Vec<String> = table.watchers.iter().cloned().collect();
            st.game_to_table.insert(game_id.clone(), tid_owned);
            (game_id, host_event, humans, watchers, tname)
        };

        for (human_name, player_id) in humans {
            self.sessions.set_user_playing(&human_name, "Dueling", &table_name);
            self.sessions.push_to_user(&human_name, host_event.clone());
            self.sessions.push_to_user(
                &human_name,
                json!({
                    "method": "START_GAME",
                    "objectId": game_id,
                    "data": {
                        "gameId": game_id,
                        "playerId": player_id,
                        "currentTableId": table_id,
                        "gameType": table_name,
                    }
                }),
            );
        }
        for watcher in watchers {
            self.sessions.push_to_user(
                &watcher,
                json!({
                    "method": "WATCHGAME",
                    "objectId": game_id,
                    "data": {"gameId": game_id, "currentTableId": table_id},
                }),
            );
        }
        info!("LobbyManager started match table={table_id} game={game_id}");
        Ok(game_id)
    }

    fn rpc_match_start(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let table_id = params.get(2).and_then(Value::as_str).unwrap_or("");
        {
            let st = self.state.lock().unwrap();
            let Some(table) = st.tables.get(table_id) else {
                return Outcome::error(INVALID_PARAMS, "Table not found");
            };
            if !table.owner.eq_ignore_ascii_case(user) {
                return Outcome::error(NOT_AUTHORIZED, "Only the table owner can start the match");
            }
            if is_system_managed_table(&table.options) {
                return Outcome::error(NOT_AUTHORIZED, "System-managed tables start automatically");
            }
            if !matches!(table.state.as_str(), "WAITING" | "READY_TO_START") {
                return Outcome::error(INVALID_PARAMS, "Table already started");
            }
        }
        self.launch_table_game(table_id, Some(user))
    }

    fn rpc_table_swap_seats(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let table_id = params.get(2).and_then(Value::as_str).unwrap_or("");
        let s1 = params.get(3).and_then(Value::as_u64).unwrap_or(0) as usize;
        let s2 = params.get(4).and_then(Value::as_u64).unwrap_or(0) as usize;
        let mut st = self.state.lock().unwrap();
        let Some(table) = st.tables.get_mut(table_id) else {
            return Outcome::error(INVALID_PARAMS, "Table not found");
        };
        if !table.owner.eq_ignore_ascii_case(user) {
            return Outcome::error(NOT_AUTHORIZED, "Only the table owner can swap seats");
        }
        if !matches!(table.state.as_str(), "WAITING" | "READY_TO_START") {
            return Outcome::error(INVALID_PARAMS, "Cannot swap seats after the match has started");
        }
        if s1 >= table.seats.len() || s2 >= table.seats.len() {
            return Outcome::error(INVALID_PARAMS, "Invalid seat number");
        }
        table.seats.swap(s1, s2);
        for (i, seat) in table.seats.iter_mut().enumerate() {
            seat.index = i;
        }
        Outcome::Result(Value::Bool(true))
    }

    fn rpc_table_remove(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let table_id = params.get(2).and_then(Value::as_str).unwrap_or("");
        let mut st = self.state.lock().unwrap();
        let Some(table) = st.tables.get(table_id) else {
            return Outcome::Result(Value::Bool(true));
        };
        if !table.owner.eq_ignore_ascii_case(user) && !caller.admin {
            return Outcome::error(NOT_AUTHORIZED, "Only the table owner can remove the table");
        }
        if !caller.admin
            && (matches!(table.state.as_str(), "DUELING" | "SIDEBOARDING") || is_competitive_options(&table.options))
        {
            return Outcome::error(NOT_AUTHORIZED, "Cannot remove an active or competitive table");
        }
        if let Some(removed) = st.tables.remove(table_id) {
            if let Some(gid) = removed.game_id {
                st.game_to_table.remove(&gid);
            }
            st.chats.remove(&removed.chat_id);
        }
        Outcome::Result(Value::Bool(true))
    }

    fn rpc_table_is_owner(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::Result(Value::Bool(false));
        };
        let table_id = params.get(2).and_then(Value::as_str).unwrap_or("");
        let st = self.state.lock().unwrap();
        let is_owner = st.tables.get(table_id).is_some_and(|t| t.owner.eq_ignore_ascii_case(user));
        Outcome::Result(Value::Bool(is_owner))
    }

    fn rpc_deck_submit(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let table_id = params.get(1).and_then(Value::as_str).unwrap_or("");
        let deck = params.get(2).cloned().unwrap_or_else(|| json!({}));
        if serde_json::to_vec(&deck).map(|v| v.len()).unwrap_or(usize::MAX) > MAX_DECK_JSON_BYTES {
            return Outcome::error(INVALID_PARAMS, "Deck payload too large");
        }
        // Route into EventManager if this table belongs to a tournament in construction
        let main_names = extract_card_names(Some(&deck), "cards");
        let side_names = extract_card_names(Some(&deck), "sideboard");
        let cmdr_names = extract_card_names(Some(&deck), "commanders");
        match self.events.submit_limited_deck(table_id, user, &main_names, &side_names) {
            Ok(true) => return Outcome::Result(Value::Bool(true)),
            Ok(false) => {}
            Err(e) => return Outcome::error(INVALID_PARAMS, e),
        }
        let (found, launch_next) = {
            let mut st = self.state.lock().unwrap();
            if let Some(table) = st.tables.get_mut(table_id) {
                let is_seated = table.seats.iter().any(|s| {
                    !is_ai_player_type(&s.player_type)
                        && s.player_name.as_deref().is_some_and(|n| n.eq_ignore_ascii_case(user))
                });
                if !is_seated {
                    return Outcome::error(NOT_AUTHORIZED, "You are not seated at this table");
                }
                if table.state == "SIDEBOARDING" {
                    let is_limited = table.options.get("limited").and_then(Value::as_bool).unwrap_or(false)
                        || table.deck_type.to_ascii_lowercase().contains("limited");
                    if is_limited && main_names.len() < 40 {
                        return Outcome::error(INVALID_PARAMS, "Limited deck must have at least 40 cards");
                    }
                    let submitted_pool = deck_multiset(&main_names, &side_names, &cmdr_names, is_limited);
                    for seat in &table.seats {
                        if !is_ai_player_type(&seat.player_type)
                            && seat.player_name.as_deref().is_some_and(|n| n.eq_ignore_ascii_case(user))
                        {
                            if let Some(orig) = seat.game1_pool.as_ref() {
                                let expected: BTreeMap<String, usize> = if is_limited {
                                    orig.iter()
                                        .filter(|(name, _)| !crate::limited::is_basic_land_name(name))
                                        .map(|(k, v)| (k.clone(), *v))
                                        .collect()
                                } else {
                                    orig.clone()
                                };
                                if submitted_pool != expected {
                                    return Outcome::error(
                                        INVALID_PARAMS,
                                        "Sideboarded deck must match your Game 1 card pool",
                                    );
                                }
                            }
                        }
                    }
                }
                for seat in &mut table.seats {
                    if !is_ai_player_type(&seat.player_type)
                        && seat.player_name.as_deref().is_some_and(|n| n.eq_ignore_ascii_case(user))
                    {
                        seat.deck = Some(deck.clone());
                    }
                }
                table.saved_decks.insert(user.to_lowercase(), deck);
                let launch = if table.state == "SIDEBOARDING" {
                    table.pending_sideboard.remove(&user.to_lowercase());
                    table.pending_sideboard.is_empty()
                } else {
                    false
                };
                (true, launch)
            } else {
                (false, false)
            }
        };
        if launch_next {
            let _ = self.launch_table_game(table_id, None);
        }
        Outcome::Result(Value::Bool(found))
    }

    fn rpc_deck_save(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let table_id = params.get(1).and_then(Value::as_str).unwrap_or("");
        let deck = params.get(2).cloned().unwrap_or_else(|| json!({}));
        if serde_json::to_vec(&deck).map(|v| v.len()).unwrap_or(usize::MAX) > MAX_DECK_JSON_BYTES {
            return Outcome::error(INVALID_PARAMS, "Deck payload too large");
        }
        let mut st = self.state.lock().unwrap();
        let Some(table) = st.tables.get_mut(table_id) else {
            return Outcome::error(INVALID_PARAMS, "Table not found");
        };
        let is_seated = table.seats.iter().any(|s| {
            !is_ai_player_type(&s.player_type) && s.player_name.as_deref().is_some_and(|n| n.eq_ignore_ascii_case(user))
        });
        if !is_seated {
            return Outcome::error(NOT_AUTHORIZED, "You are not seated at this table");
        }
        table.saved_decks.insert(user.to_lowercase(), deck);
        Outcome::Result(Value::Bool(true))
    }

    fn rpc_chat_join(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Log in first");
        };
        let chat_id = params.first().and_then(Value::as_str).unwrap_or(MAIN_ROOM_CHAT_ID);
        if chat_id == MAIN_ROOM_CHAT_ID {
            let mut st = self.state.lock().unwrap();
            let room = st
                .chats
                .entry(chat_id.to_string())
                .or_insert_with(|| ChatRoom { members: HashSet::new(), history: Vec::new() });
            room.members.insert(user.to_string());
            return Outcome::Result(Value::Bool(true));
        }
        if let Some(allowed) = self.events.can_join_tournament_chat(chat_id, user) {
            if !allowed && !caller.admin {
                return Outcome::error(NOT_AUTHORIZED, "Not allowed to join this tournament chat");
            }
            let mut st = self.state.lock().unwrap();
            let room = st
                .chats
                .entry(chat_id.to_string())
                .or_insert_with(|| ChatRoom { members: HashSet::new(), history: Vec::new() });
            room.members.insert(user.to_string());
            return Outcome::Result(Value::Bool(true));
        }
        let mut st = self.state.lock().unwrap();
        let allowed_table = st.tables.values().find(|t| t.chat_id == chat_id).map(|t| {
            let is_member = t.owner.eq_ignore_ascii_case(user)
                || t.seats.iter().any(|s| s.player_name.as_deref().is_some_and(|n| n.eq_ignore_ascii_case(user)))
                || t.watchers.iter().any(|w| w.eq_ignore_ascii_case(user));
            let spectators_ok =
                t.options.get("spectatorsAllowed").and_then(Value::as_bool).unwrap_or(true) && t.password.is_empty();
            caller.admin || is_member || spectators_ok
        });
        match allowed_table {
            Some(true) => {
                let room = st
                    .chats
                    .entry(chat_id.to_string())
                    .or_insert_with(|| ChatRoom { members: HashSet::new(), history: Vec::new() });
                room.members.insert(user.to_string());
                Outcome::Result(Value::Bool(true))
            }
            Some(false) => Outcome::error(NOT_AUTHORIZED, "Not allowed to join this table chat"),
            None => Outcome::error(NOT_AUTHORIZED, "Chat room not found"),
        }
    }

    fn rpc_chat_leave(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::Result(Value::Bool(true));
        };
        let chat_id = params.first().and_then(Value::as_str).unwrap_or("");
        let mut st = self.state.lock().unwrap();
        if let Some(room) = st.chats.get_mut(chat_id) {
            room.members.remove(user);
        }
        Outcome::Result(Value::Bool(true))
    }

    fn rpc_chat_send_message(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Log in before chatting");
        };
        if self.sessions.is_muted(user) {
            return Outcome::error(NOT_AUTHORIZED, "You are muted");
        }
        let chat_id = params.first().and_then(Value::as_str).unwrap_or("");
        let message = params.get(2).and_then(Value::as_str).unwrap_or("").trim();
        if message.is_empty() {
            return Outcome::Result(Value::Bool(true));
        }
        if message.chars().count() > MAX_CHAT_MESSAGE_CHARS {
            return Outcome::error(INVALID_PARAMS, "Message is too long");
        }
        let escaped_message = escape_html(message);
        let (recipients, event) = {
            let mut st = self.state.lock().unwrap();
            let Some(room) = st.chats.get_mut(chat_id) else {
                return Outcome::error(NOT_AUTHORIZED, "Join the chat before posting to it");
            };
            if !room.members.contains(user) && chat_id != MAIN_ROOM_CHAT_ID {
                return Outcome::error(NOT_AUTHORIZED, "Join the chat before posting to it");
            }
            let event = json!({
                "method": "CHATMESSAGE",
                "objectId": chat_id,
                "data": {
                    "username": user,
                    "message": escaped_message,
                    "time": now_ms(),
                    "color": "BLUE",
                    "messageType": "TALK",
                }
            });
            room.history.push(event.clone());
            if room.history.len() > 200 {
                room.history.remove(0);
            }
            let user_lc = user.to_lowercase();
            let members: Vec<String> = room.members.iter().cloned().collect();
            let recipients: Vec<String> = members
                .into_iter()
                .filter(|m| !st.ignored.get(&m.to_lowercase()).is_some_and(|set| set.contains(&user_lc)))
                .collect();
            (recipients, event)
        };
        for recipient in recipients {
            self.sessions.push_to_user(&recipient, event.clone());
        }
        Outcome::Result(Value::Bool(true))
    }

    fn rpc_chat_set_ignored(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Log in before setting who you ignore");
        };
        let names: HashSet<String> = params
            .first()
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .take(200)
                    .filter_map(Value::as_str)
                    .map(|s| s.trim().to_lowercase())
                    .filter(|s| !s.is_empty())
                    .collect()
            })
            .unwrap_or_default();
        self.state.lock().unwrap().ignored.insert(user.to_lowercase(), names);
        Outcome::Result(Value::Bool(true))
    }

    fn rpc_chat_find_by_game(&self, params: &[Value]) -> Outcome {
        let gid = params.first().and_then(Value::as_str).unwrap_or("");
        let st = self.state.lock().unwrap();
        let chat = st
            .game_to_table
            .get(gid)
            .and_then(|tid| st.tables.get(tid))
            .map(|t| Value::String(t.chat_id.clone()))
            .unwrap_or(Value::Null);
        Outcome::Result(chat)
    }

    fn rpc_chat_find_by_table(&self, params: &[Value]) -> Outcome {
        let tid = params.first().and_then(Value::as_str).unwrap_or("");
        let st = self.state.lock().unwrap();
        let chat = st.tables.get(tid).map(|t| Value::String(t.chat_id.clone())).unwrap_or(Value::Null);
        Outcome::Result(chat)
    }

    fn rpc_chat_find_by_tournament(&self, params: &[Value]) -> Outcome {
        let tid = params.first().and_then(Value::as_str).unwrap_or("");
        if let Some(cid) = self.events.tournament_chat_id(tid) {
            return Outcome::Result(Value::String(cid));
        }
        Outcome::Result(Value::Null)
    }
}

fn quits_match(reason: &str) -> bool {
    reason == "quit"
        || reason.starts_with("quit,")
        || reason == "timed out"
        || reason == "stopped"
        || reason == "test ended"
}

fn normalize_player_type(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return "HUMAN".into();
    }
    match trimmed.to_ascii_lowercase().as_str() {
        "human" => "HUMAN".into(),
        "computer - mad" | "computer_mad" => "COMPUTER_MAD".into(),
        "computer - draftbot" | "computer_draft_bot" => "COMPUTER_DRAFT_BOT".into(),
        "computer - monte carlo" | "computer_monte_carlo" => "COMPUTER_MONTE_CARLO".into(),
        _ => trimmed.to_string(),
    }
}

fn is_ai_player_type(player_type: &str) -> bool {
    let lower = player_type.to_lowercase();
    lower.contains("computer") || lower.contains("ai")
}

fn is_commander_game_type(game_type: &str) -> bool {
    let lower = game_type.to_lowercase();
    lower.contains("commander")
        || lower.contains("brawl")
        || lower.contains("oathbreaker")
        || lower.contains("tiny leaders")
}

fn is_companion_card(name: &str) -> bool {
    matches!(
        name,
        "Gyruda, Doom of Depths"
            | "Jegantha, the Wellspring"
            | "Kaheera, the Orphanguard"
            | "Keruga, the Macrosage"
            | "Lurrus of the Dream-Den"
            | "Lutri, the Spellchaser"
            | "Obosh, the Preypiercer"
            | "Umori, the Collector"
            | "Yorion, Sky Nomad"
            | "Zirda, the Dawnwaker"
    )
}

fn default_starting_life(game_type: &str, deck_type: &str) -> i64 {
    let gt = game_type.to_lowercase();
    let dt = deck_type.to_lowercase();
    if gt.contains("brawl") {
        if gt.contains("free for all") {
            30
        } else {
            25
        }
    } else if gt.contains("tiny leaders") {
        25
    } else if gt.contains("two headed giant") {
        30
    } else if gt.contains("commander") {
        if dt.contains("duel commander") {
            20
        } else {
            40
        }
    } else {
        20
    }
}

fn parse_mulligan_kind(raw: Option<&str>, deck_type: &str) -> &'static str {
    match raw {
        Some("SMOOTHED_LONDON" | "SmoothedLondon") => "SmoothedLondon",
        Some("VANCOUVER" | "Vancouver") => "Vancouver",
        Some("PARIS" | "Paris") => "Paris",
        Some("CANADIAN_HIGHLANDER" | "CanadianHighlander") => "CanadianHighlander",
        Some("LONDON" | "London") => "London",
        Some("GAME_DEFAULT") | None => {
            if deck_type.to_lowercase().contains("canadian highlander") {
                "CanadianHighlander"
            } else {
                "London"
            }
        }
        Some(_) => "London",
    }
}

fn parse_match_time_limit(raw: &str) -> u64 {
    raw.strip_prefix("MIN")
        .and_then(|rest| rest.trim_start_matches('_').parse::<u64>().ok())
        .map(|mins| mins * 60)
        .unwrap_or(0)
}

fn parse_match_buffer_time(raw: &str) -> u64 {
    raw.strip_prefix("SEC").and_then(|rest| rest.trim_start_matches('_').parse::<u64>().ok()).unwrap_or(0)
}

fn extract_cards_and_printings(deck: Option<&Value>, field: &str) -> (Vec<String>, Vec<String>) {
    let Some(val) = deck.and_then(|d| d.get(field)) else {
        return (Vec::new(), Vec::new());
    };
    let mut names = Vec::new();
    let mut printings = Vec::new();
    let iter_items: Vec<&Value> = if let Some(arr) = val.as_array() {
        arr.iter().collect()
    } else if let Some(map) = val.as_object() {
        map.values().collect()
    } else {
        return (Vec::new(), Vec::new());
    };
    for item in iter_items {
        if names.len() >= crate::validate::MAX_CARDS_PER_DECK {
            break;
        }
        if let Some(s) = item.as_str() {
            let trimmed = s.trim();
            if !trimmed.is_empty() {
                names.push(trimmed.to_string());
                printings.push(String::new());
            }
        } else if let Some(name) = item
            .get("cardName")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .or_else(|| item.get("name").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()))
        {
            let qty = item.get("amount").or_else(|| item.get("quantity")).and_then(Value::as_u64).unwrap_or(1) as usize;
            let set_code = item
                .get("setCode")
                .and_then(Value::as_str)
                .or_else(|| item.get("expansionSetCode").and_then(Value::as_str))
                .unwrap_or("")
                .trim();
            let card_number = item.get("cardNumber").and_then(Value::as_str).unwrap_or("").trim();
            let printing = if !set_code.is_empty() && !card_number.is_empty() {
                format!("{set_code}:{card_number}")
            } else {
                String::new()
            };
            let remaining = crate::validate::MAX_CARDS_PER_DECK.saturating_sub(names.len());
            for _ in 0..qty.min(100).min(remaining) {
                names.push(name.to_string());
                printings.push(printing.clone());
            }
        }
    }
    (names, printings)
}

fn extract_card_names(deck: Option<&Value>, field: &str) -> Vec<String> {
    extract_cards_and_printings(deck, field).0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::ServerConfig;
    use tokio::sync::mpsc;

    fn req(method: &str, params: Vec<Value>) -> Request {
        Request { id: Some(json!(1)), method: method.into(), params }
    }

    #[tokio::test]
    async fn lobby_table_chat_and_presence_lifecycle() {
        let sessions = SessionManager::in_memory(ServerConfig::default()).await.unwrap();
        let events = EventManager::new();
        let lobby = LobbyManager::in_memory(sessions.clone(), events).await.unwrap();

        let (tx1, mut rx1) = mpsc::unbounded_channel();
        let (tx2, mut rx2) = mpsc::unbounded_channel();
        sessions.register_connection(1, "127.0.0.1", tx1);
        sessions.register_connection(2, "127.0.0.2", tx2);

        let alice = Caller { user: Some("Alice".into()), ip: "127.0.0.1".into(), connection: 1, ..Caller::default() };
        let bob = Caller { user: Some("Bob".into()), ip: "127.0.0.2".into(), connection: 2, ..Caller::default() };
        sessions.call(&alice, &req("connectUser", vec![json!("Alice"), json!(""), json!("s1")])).await;
        sessions.call(&bob, &req("connectUser", vec![json!("Bob"), json!(""), json!("s2")])).await;

        // Presence hidden hides Alice from Bob in roomGetUsers
        let res = lobby.call(&alice, &req("presenceSet", vec![json!("hidden")])).await;
        assert_eq!(res, Outcome::Result(json!({"status": "hidden"})));
        let Outcome::Result(rooms) = lobby.call(&bob, &req("roomGetUsers", vec![json!(MAIN_ROOM_ID)])).await else {
            panic!("expected rooms");
        };
        let names: Vec<&str> =
            rooms[0]["usersView"].as_array().unwrap().iter().filter_map(|u| u["userName"].as_str()).collect();
        assert_eq!(names, vec!["Bob"]);

        // Create table, join both seats, start match
        let Outcome::Result(tv) = lobby
            .call(&alice, &req("roomCreateTable", vec![json!("s1"), json!(MAIN_ROOM_ID), json!({"name": "Duel 1"})]))
            .await
        else {
            panic!("expected TableView");
        };
        let tid = tv["tableId"].as_str().unwrap().to_string();
        assert_eq!(
            lobby
                .call(
                    &alice,
                    &req(
                        "roomJoinTable",
                        vec![
                            json!("s1"),
                            json!(MAIN_ROOM_ID),
                            json!(tid),
                            json!("Alice"),
                            json!("Human"),
                            json!(6),
                            json!({})
                        ]
                    )
                )
                .await,
            Outcome::Result(json!(true))
        );
        assert_eq!(
            lobby
                .call(
                    &bob,
                    &req(
                        "roomJoinTable",
                        vec![
                            json!("s2"),
                            json!(MAIN_ROOM_ID),
                            json!(tid),
                            json!("Bob"),
                            json!("Human"),
                            json!(6),
                            json!({})
                        ]
                    )
                )
                .await,
            Outcome::Result(json!(true))
        );

        // Chat with ignore
        let Outcome::Result(Value::String(chat_id)) =
            lobby.call(&alice, &req("chatFindByTable", vec![json!(tid)])).await
        else {
            panic!("expected chat id");
        };
        lobby.call(&bob, &req("chatSetIgnored", vec![json!(["Alice"])])).await;
        lobby.call(&alice, &req("chatSendMessage", vec![json!(chat_id), json!("Alice"), json!("glhf")])).await;
        assert!(rx1.try_recv().is_ok());
        assert!(rx2.try_recv().is_err());

        // Start match pushes HOST_GAME + START_GAME to both players
        assert_eq!(
            lobby.call(&alice, &req("matchStart", vec![json!("s1"), json!(MAIN_ROOM_ID), json!(tid)])).await,
            Outcome::Result(json!(true))
        );
        assert!(rx1.try_recv().is_ok());
        assert!(rx2.try_recv().is_ok());
    }

    #[tokio::test]
    async fn wire_format_host_game_views_watch_and_finished_matches() {
        let sessions = SessionManager::in_memory(ServerConfig::default()).await.unwrap();
        let events = EventManager::new();
        let lobby = LobbyManager::in_memory(sessions.clone(), events).await.unwrap();

        let (tx_a, mut rx_a) = mpsc::unbounded_channel();
        let (tx_w, mut rx_w) = mpsc::unbounded_channel();
        sessions.register_connection(1, "127.0.0.1", tx_a);
        sessions.register_connection(2, "127.0.0.2", tx_w);

        let alice = Caller { user: Some("Alice".into()), ip: "127.0.0.1".into(), connection: 1, ..Caller::default() };
        let watcher =
            Caller { user: Some("Watcher".into()), ip: "127.0.0.2".into(), connection: 2, ..Caller::default() };
        sessions.call(&alice, &req("connectUser", vec![json!("Alice"), json!(""), json!("s1")])).await;
        sessions.call(&watcher, &req("connectUser", vec![json!("Watcher"), json!(""), json!("s2")])).await;

        // playerDirectory reflects accounts_enabled() == false
        let Outcome::Result(dir) = lobby.call(&alice, &req("playerDirectory", vec![json!(""), json!(0)])).await else {
            panic!("expected directory");
        };
        assert_eq!(dir["enabled"], false);
        assert_eq!(dir["players"], json!([]));

        // roomGetUsers uses UsersView field names
        let Outcome::Result(rooms) = lobby.call(&alice, &req("roomGetUsers", vec![json!(MAIN_ROOM_ID)])).await else {
            panic!("expected rooms");
        };
        let u0 = &rooms[0]["usersView"][0];
        assert!(u0.get("infoGames").is_some());
        assert!(u0.get("infoPing").is_some());
        assert!(u0.get("matchHistory").is_some());

        // Create Commander table with Human + AI seat and full options
        let Outcome::Result(tv) = lobby
            .call(
                &alice,
                &req(
                    "roomCreateTable",
                    vec![
                        json!("s1"),
                        json!(MAIN_ROOM_ID),
                        json!({
                            "name": "EDH Pod",
                            "gameType": "Commander Two Player Duel",
                            "deckType": "Constructed - Commander",
                            "password": "pw",
                            "playerTypes": ["Human", "COMPUTER_MAD"],
                            "freeMulligans": 1,
                            "mulliganType": "VANCOUVER",
                            "matchTimeLimit": "MIN__20",
                            "matchBufferTime": "SEC__05",
                            "rollbackTurnsAllowed": false,
                            "customStartLifeEnabled": true,
                            "customStartLife": 40,
                            "customStartHandSizeEnabled": true,
                            "customStartHandSize": 8,
                            "attackOption": "LEFT",
                            "seed": 42,
                            "localAi": {"modelId": "tiny", "quant": "q8_0", "iters": 64, "buckets": 4096},
                        }),
                    ],
                ),
            )
            .await
        else {
            panic!("expected TableView");
        };
        assert_eq!(tv["tableName"], "EDH Pod");
        assert_eq!(tv["passworded"], true);
        assert_eq!(tv["isTournament"], false);
        assert_eq!(tv["spectatorsAllowed"], true);
        assert_eq!(tv["limited"], false);
        assert_eq!(tv["rated"], false);
        assert_eq!(tv["quitRatio"], 0);
        assert_eq!(tv["minimumRating"], 0);
        assert_eq!(tv["skillLevel"], "CASUAL");
        assert_eq!(tv["seatsInfo"], "0/2");
        assert_eq!(tv["seats"][0]["playerType"], "HUMAN");
        assert_eq!(tv["seats"][1]["playerType"], "COMPUTER_MAD");

        let tid = tv["tableId"].as_str().unwrap().to_string();
        let deck = json!({
            "cards": [
                {"cardName": "Forest", "setCode": "FDN", "cardNumber": "280", "amount": 2},
                {"cardName": "Sol Ring", "setCode": "CMM", "cardNumber": "410", "quantity": 1},
            ],
            "sideboard": [
                {"cardName": "Omnath, Locus of Mana", "setCode": "WWK", "cardNumber": "109", "amount": 1},
                {"cardName": "Umori, the Collector", "setCode": "IKO", "cardNumber": "231", "amount": 1},
            ],
        });

        // AI joins BEFORE Human: should take seat 1 (COMPUTER_MAD), leaving seat 0 for Human
        assert_eq!(
            lobby
                .call(
                    &alice,
                    &req(
                        "roomJoinTable",
                        vec![
                            json!("s1"),
                            json!(MAIN_ROOM_ID),
                            json!(tid),
                            json!("Bot"),
                            json!("COMPUTER_MAD"),
                            json!(7),
                            deck.clone(),
                            json!("pw"),
                        ],
                    ),
                )
                .await,
            Outcome::Result(json!(true))
        );
        assert_eq!(
            lobby
                .call(
                    &alice,
                    &req(
                        "roomJoinTable",
                        vec![
                            json!("s1"),
                            json!(MAIN_ROOM_ID),
                            json!(tid),
                            json!("Alice"),
                            json!("Human"),
                            json!(6),
                            deck,
                            json!("pw"),
                        ],
                    ),
                )
                .await,
            Outcome::Result(json!(true))
        );

        let Outcome::Result(tv2) =
            lobby.call(&alice, &req("roomGetTableById", vec![json!(MAIN_ROOM_ID), json!(tid)])).await
        else {
            panic!("expected TableView");
        };
        assert_eq!(tv2["controllerName"], "Alice, Bot");
        assert_eq!(tv2["seats"][0]["playerName"], "Alice");
        assert_eq!(tv2["seats"][0]["playerType"], "HUMAN");
        assert_eq!(tv2["seats"][1]["playerName"], "Bot");
        assert_eq!(tv2["seats"][1]["playerType"], "COMPUTER_MAD");

        // Start match and inspect HOST_GAME + START_GAME
        assert_eq!(
            lobby.call(&alice, &req("matchStart", vec![json!("s1"), json!(MAIN_ROOM_ID), json!(tid)])).await,
            Outcome::Result(json!(true))
        );
        let crate::session::PushEvent::Event(host_evt) = rx_a.try_recv().unwrap() else {
            panic!("expected HOST_GAME");
        };
        assert_eq!(host_evt["method"], "HOST_GAME");
        let gid = host_evt["objectId"].as_str().unwrap().to_string();
        let data = &host_evt["data"];
        assert_eq!(data["seed"], 42);
        assert_eq!(data["startingLife"], 40);
        assert_eq!(data["freeMulligans"], 1);
        assert_eq!(data["rollbackTurns"], false);
        assert_eq!(data["startHandSize"], 8);
        assert_eq!(data["mulliganKind"], "Vancouver");
        assert_eq!(data["aiSkill"], 7);
        assert_eq!(data["attackOption"], "LEFT");
        assert_eq!(data["priorityTime"], 1200);
        assert_eq!(data["bufferTime"], 5);
        assert_eq!(data["gameType"], "Commander Two Player Duel");
        assert_eq!(data["localAi"]["ownerUser"], "Alice");
        assert_eq!(data["seats"][0]["name"], "Alice");
        assert_eq!(data["seats"][0]["human"], true);
        assert_eq!(data["seats"][0]["deck"], json!(["Forest", "Forest", "Sol Ring"]));
        assert_eq!(data["seats"][0]["printings"], json!(["FDN:280", "FDN:280", "CMM:410"]));
        assert_eq!(data["seats"][0]["commanders"], json!(["Omnath, Locus of Mana"]));
        assert_eq!(data["seats"][0]["commanderPrintings"], json!(["WWK:109"]));
        assert_eq!(data["seats"][0]["sideboard"], json!(["Umori, the Collector"]));
        assert_eq!(data["seats"][0]["sideboardPrintings"], json!(["IKO:231"]));
        assert_eq!(data["seats"][1]["human"], false);

        let crate::session::PushEvent::Event(start_evt) = rx_a.try_recv().unwrap() else {
            panic!("expected START_GAME");
        };
        assert_eq!(start_evt["method"], "START_GAME");
        assert_eq!(start_evt["data"]["gameId"], gid);
        assert_eq!(start_evt["data"]["currentTableId"], tid);

        // roomWatchTable requires password when table is passworded
        assert!(matches!(
            lobby.call(&watcher, &req("roomWatchTable", vec![json!("s2"), json!(MAIN_ROOM_ID), json!(tid)])).await,
            Outcome::Error { code: NOT_AUTHORIZED, .. }
        ));
        // roomWatchTable with valid password emits WATCHGAME with gameId & currentTableId
        assert_eq!(
            lobby
                .call(&watcher, &req("roomWatchTable", vec![json!("s2"), json!(MAIN_ROOM_ID), json!(tid), json!("pw")]))
                .await,
            Outcome::Result(json!(true))
        );
        let crate::session::PushEvent::Event(watch_evt) = rx_w.try_recv().unwrap() else {
            panic!("expected WATCHGAME");
        };
        assert_eq!(watch_evt["method"], "WATCHGAME");
        assert_eq!(watch_evt["objectId"], gid);
        assert_eq!(watch_evt["data"], json!({"gameId": gid, "currentTableId": tid}));

        // record_finished_match populates MatchView fields
        lobby.record_finished_match(&gid, Some("Alice"), "over").await;
        let Outcome::Result(finished) =
            lobby.call(&alice, &req("roomGetFinishedMatches", vec![json!(MAIN_ROOM_ID)])).await
        else {
            panic!("expected finished matches");
        };
        let fm = &finished[0];
        assert_eq!(fm["matchName"], "EDH Pod");
        assert_eq!(fm["tableId"], tid);
        assert_eq!(fm["games"], json!([gid]));
        assert_eq!(fm["isTournament"], false);
        assert_eq!(fm["rated"], false);
        assert_eq!(fm["replayAvailable"], false);
    }

    #[tokio::test]
    async fn bo3_two_one_match_lifecycle_and_end_game_info() {
        let sessions = SessionManager::in_memory(ServerConfig::default()).await.unwrap();
        let events = EventManager::new();
        let lobby = LobbyManager::in_memory(sessions.clone(), events).await.unwrap();

        let (tx_a, mut rx_a) = mpsc::unbounded_channel();
        let (tx_b, mut rx_b) = mpsc::unbounded_channel();
        let (tx_w, mut rx_w) = mpsc::unbounded_channel();
        sessions.register_connection(1, "127.0.0.1", tx_a);
        sessions.register_connection(2, "127.0.0.2", tx_b);
        sessions.register_connection(3, "127.0.0.3", tx_w);

        let alice = Caller { user: Some("Alice".into()), ip: "127.0.0.1".into(), connection: 1, ..Caller::default() };
        let bob = Caller { user: Some("Bob".into()), ip: "127.0.0.2".into(), connection: 2, ..Caller::default() };
        let watcher =
            Caller { user: Some("Watcher".into()), ip: "127.0.0.3".into(), connection: 3, ..Caller::default() };
        sessions.call(&alice, &req("connectUser", vec![json!("Alice"), json!(""), json!("s1")])).await;
        sessions.call(&bob, &req("connectUser", vec![json!("Bob"), json!(""), json!("s2")])).await;
        sessions.call(&watcher, &req("connectUser", vec![json!("Watcher"), json!(""), json!("s3")])).await;

        let Outcome::Result(tv) = lobby
            .call(
                &alice,
                &req(
                    "roomCreateTable",
                    vec![
                        json!("s1"),
                        json!(MAIN_ROOM_ID),
                        json!({"name": "Bo3 Match", "winsNeeded": 2, "playerTypes": ["HUMAN", "HUMAN"]}),
                    ],
                ),
            )
            .await
        else {
            panic!("expected TableView");
        };
        let tid = tv["tableId"].as_str().unwrap().to_string();
        let deck = json!({"cards": [{"cardName": "Mountain", "amount": 20}], "sideboard": [{"cardName": "Pyroblast", "amount": 2}]});
        for (caller, sid, name) in [(&alice, "s1", "Alice"), (&bob, "s2", "Bob")] {
            assert_eq!(
                lobby
                    .call(
                        caller,
                        &req(
                            "roomJoinTable",
                            vec![
                                json!(sid),
                                json!(MAIN_ROOM_ID),
                                json!(tid),
                                json!(name),
                                json!("HUMAN"),
                                json!(6),
                                deck.clone(),
                            ]
                        )
                    )
                    .await,
                Outcome::Result(json!(true))
            );
        }
        assert_eq!(
            lobby.call(&watcher, &req("roomWatchTable", vec![json!("s3"), json!(MAIN_ROOM_ID), json!(tid)])).await,
            Outcome::Result(json!(true))
        );

        let drain_events = |rx: &mut mpsc::UnboundedReceiver<crate::session::PushEvent>| -> Vec<Value> {
            let mut out = Vec::new();
            while let Ok(ev) = rx.try_recv() {
                if let crate::session::PushEvent::Event(v) = ev {
                    out.push(v);
                }
            }
            out
        };

        // Game 1 starts
        assert_eq!(
            lobby.call(&alice, &req("matchStart", vec![json!("s1"), json!(MAIN_ROOM_ID), json!(tid)])).await,
            Outcome::Result(json!(true))
        );
        let a_evts = drain_events(&mut rx_a);
        let b_evts = drain_events(&mut rx_b);
        let _w_evts = drain_events(&mut rx_w);
        let gid1 = a_evts.iter().find(|e| e["method"] == "START_GAME").unwrap()["data"]["gameId"]
            .as_str()
            .unwrap()
            .to_string();
        assert!(b_evts.iter().any(|e| e["method"] == "START_GAME" && e["data"]["gameId"] == gid1));

        // Game 1 ends: Alice wins (1-0) -> table stays alive in SIDEBOARDING
        let out1 = lobby.record_game_result(&gid1, Some("Alice"), "over", 6, None, &[]).await.unwrap();
        assert!(!out1.match_over);
        assert_eq!(lobby.table_count(), 1);
        let Outcome::Result(tv_mid1) =
            lobby.call(&alice, &req("roomGetTableById", vec![json!(MAIN_ROOM_ID), json!(tid)])).await
        else {
            panic!("table should still exist after game 1");
        };
        assert_eq!(tv_mid1["tableState"], "SIDEBOARDING");
        let Outcome::Result(fin1) = lobby.call(&alice, &req("roomGetFinishedMatches", vec![json!(MAIN_ROOM_ID)])).await
        else {
            panic!("expected finished matches");
        };
        assert!(fin1.as_array().unwrap().is_empty());

        let a_end1 = drain_events(&mut rx_a);
        let b_end1 = drain_events(&mut rx_b);
        let w_end1 = drain_events(&mut rx_w);
        let a_info1 = a_end1.iter().find(|e| e["method"] == "END_GAME_INFO").expect("Alice END_GAME_INFO");
        assert_eq!(a_info1["objectId"], gid1);
        assert_eq!(a_info1["data"]["won"], true);
        assert_eq!(a_info1["data"]["wins"], 1);
        assert_eq!(a_info1["data"]["loses"], 0);
        assert_eq!(a_info1["data"]["winsNeeded"], 2);
        assert!(a_info1["data"]["matchView"]["endTime"].is_null());
        assert!(a_end1.iter().any(|e| e["method"] == "SIDEBOARD"));
        let b_info1 = b_end1.iter().find(|e| e["method"] == "END_GAME_INFO").expect("Bob END_GAME_INFO");
        assert_eq!(b_info1["data"]["won"], false);
        assert_eq!(b_info1["data"]["wins"], 0);
        assert_eq!(b_info1["data"]["loses"], 1);
        assert!(b_end1.iter().any(|e| e["method"] == "SIDEBOARD"));
        assert!(w_end1.iter().any(|e| e["method"] == "END_GAME_INFO"));

        // Sideboard submit launches Game 2 once both humans submit
        assert_eq!(
            lobby.call(&alice, &req("deckSubmit", vec![json!("s1"), json!(tid), deck.clone()])).await,
            Outcome::Result(json!(true))
        );
        assert!(drain_events(&mut rx_a).is_empty(), "game 2 waits until Bob submits sideboard");
        assert_eq!(
            lobby.call(&bob, &req("deckSubmit", vec![json!("s2"), json!(tid), deck.clone()])).await,
            Outcome::Result(json!(true))
        );
        let a_g2 = drain_events(&mut rx_a);
        let b_g2 = drain_events(&mut rx_b);
        let _w_g2 = drain_events(&mut rx_w);
        let host2 = a_g2.iter().find(|e| e["method"] == "HOST_GAME").expect("Game 2 HOST_GAME");
        let gid2 = host2["objectId"].as_str().unwrap().to_string();
        assert_ne!(gid2, gid1);
        assert!(b_g2.iter().any(|e| e["method"] == "START_GAME" && e["data"]["gameId"] == gid2));

        // Game 2 ends: Bob wins via concede (1-1) -> table still stays alive
        let out2 = lobby.record_game_result(&gid2, Some("Bob"), "conceded", 5, None, &[]).await.unwrap();
        assert!(!out2.match_over);
        assert_eq!(lobby.table_count(), 1);
        let a_end2 = drain_events(&mut rx_a);
        let b_end2 = drain_events(&mut rx_b);
        let _w_end2 = drain_events(&mut rx_w);
        let a_info2 = a_end2.iter().find(|e| e["method"] == "END_GAME_INFO").expect("Alice Game 2 END_GAME_INFO");
        assert_eq!(a_info2["data"]["won"], false);
        assert_eq!(a_info2["data"]["wins"], 1);
        assert_eq!(a_info2["data"]["loses"], 1);
        let b_info2 = b_end2.iter().find(|e| e["method"] == "END_GAME_INFO").expect("Bob Game 2 END_GAME_INFO");
        assert_eq!(b_info2["data"]["won"], true);
        assert_eq!(b_info2["data"]["wins"], 1);
        assert_eq!(b_info2["data"]["loses"], 1);

        // Submit sideboard for Game 3
        lobby.call(&alice, &req("deckSubmit", vec![json!("s1"), json!(tid), deck.clone()])).await;
        lobby.call(&bob, &req("deckSubmit", vec![json!("s2"), json!(tid), deck])).await;
        let a_g3 = drain_events(&mut rx_a);
        let _b_g3 = drain_events(&mut rx_b);
        let _w_g3 = drain_events(&mut rx_w);
        let gid3 =
            a_g3.iter().find(|e| e["method"] == "START_GAME").unwrap()["data"]["gameId"].as_str().unwrap().to_string();
        assert_ne!(gid3, gid2);

        // Game 3 ends: Alice wins (2-1) -> match over, table moves to finished_matches
        let out3 = lobby.record_game_result(&gid3, Some("Alice"), "over", 7, None, &[]).await.unwrap();
        assert!(out3.match_over);
        assert_eq!(out3.match_winner.as_deref(), Some("Alice"));
        assert_eq!(lobby.table_count(), 0);

        let a_end3 = drain_events(&mut rx_a);
        let b_end3 = drain_events(&mut rx_b);
        let w_end3 = drain_events(&mut rx_w);
        let a_info3 = a_end3.iter().find(|e| e["method"] == "END_GAME_INFO").expect("Alice Game 3 END_GAME_INFO");
        assert_eq!(a_info3["data"]["won"], true);
        assert_eq!(a_info3["data"]["wins"], 2);
        assert_eq!(a_info3["data"]["loses"], 1);
        assert_eq!(a_info3["data"]["matchInfo"], "You won the match!");
        assert!(a_info3["data"]["matchView"]["endTime"].is_i64());
        assert_eq!(a_info3["data"]["matchView"]["games"], json!([gid1, gid2, gid3]));
        let b_info3 = b_end3.iter().find(|e| e["method"] == "END_GAME_INFO").expect("Bob Game 3 END_GAME_INFO");
        assert_eq!(b_info3["data"]["matchInfo"], "Alice won the match!");
        assert!(w_end3.iter().any(|e| e["method"] == "END_GAME_INFO"));

        let Outcome::Result(fin3) = lobby.call(&alice, &req("roomGetFinishedMatches", vec![json!(MAIN_ROOM_ID)])).await
        else {
            panic!("expected finished matches");
        };
        let arr = fin3.as_array().unwrap();
        assert_eq!(arr.len(), 1);
        assert_eq!(arr[0]["games"], json!([gid1, gid2, gid3]));
        assert_eq!(arr[0]["result"], "Alice won (2-1, over)");
        assert_eq!(sessions.online_sessions().iter().find(|s| s.user_name == "Alice").unwrap().playing, "");
    }

    #[test]
    fn extract_cards_and_printings_skips_blank_entries() {
        let deck = json!({
            "cards": [
                "",
                "   ",
                {"cardName": "", "amount": 2},
                {"cardName": "   ", "name": "Mountain", "amount": 1, "setCode": "FDN", "cardNumber": "279"},
                {"cardName": "Plains", "amount": 2}
            ]
        });
        let (names, printings) = extract_cards_and_printings(Some(&deck), "cards");
        assert_eq!(names, vec!["Mountain", "Plains", "Plains"]);
        assert_eq!(printings, vec!["FDN:279", "", ""]);

        let view_deck = deck_lists_to_deck_view(&json!({
            "cards": [{"cardName": "Mountain", "setCode": "FDN", "cardNumber": "279", "amount": 2}]
        }));
        let (v_names, v_printings) = extract_cards_and_printings(Some(&view_deck), "cards");
        assert_eq!(v_names, vec!["Mountain", "Mountain"]);
        assert_eq!(v_printings, vec!["FDN:279", "FDN:279"]);
    }

    #[tokio::test]
    async fn start_error_reports_clear_message_instead_of_draw() {
        let sessions = SessionManager::in_memory(ServerConfig::default()).await.unwrap();
        let lobby = LobbyManager::in_memory(sessions.clone(), EventManager::new()).await.unwrap();
        let (tx1, mut rx1) = mpsc::unbounded_channel();
        sessions.register_connection(1, "127.0.0.1", tx1);
        let alice = Caller { user: Some("Alice".into()), ip: "127.0.0.1".into(), connection: 1, ..Caller::default() };
        sessions.call(&alice, &req("connectUser", vec![json!("Alice"), json!(""), json!("s1")])).await;
        let deck = json!({"name": "D", "cards": [{"cardName": "Mountain", "amount": 60}]});
        let (_tid, gid) = lobby
            .create_and_start_match(
                "Alice",
                "Test",
                "Two Player Duel",
                "Constructed - Freeform",
                json!({}),
                vec![
                    SeatLaunch { name: "Alice".into(), player_type: "HUMAN".into(), skill: 5, deck: deck.clone() },
                    SeatLaunch { name: "Bot".into(), player_type: "COMPUTER_MAD".into(), skill: 5, deck },
                ],
            )
            .unwrap();
        let _outcome = lobby
            .record_game_result(
                &gid,
                None,
                "error: card not yet implemented in Playmat: Seven of Nine, Tertiary Adjunct",
                0,
                None,
                &[],
            )
            .await
            .expect("outcome");
        let mut end_info: Option<Value> = None;
        while let Ok(msg) = rx1.try_recv() {
            if let crate::session::PushEvent::Event(v) = msg {
                if v["method"] == "END_GAME_INFO" {
                    end_info = Some(v["data"].clone());
                }
            }
        }
        let end_info = end_info.expect("alice END_GAME_INFO");
        assert_eq!(end_info["matchInfo"], "Match aborted.");
        assert!(end_info["gameInfo"].as_str().unwrap().contains("The game could not start:"));
        assert!(end_info["gameInfo"].as_str().unwrap().contains("Seven of Nine, Tertiary Adjunct"));
        assert!(!end_info["gameInfo"].as_str().unwrap().to_lowercase().contains("draw"));
    }

    #[tokio::test]
    async fn security_create_table_strips_internal_options_and_keeps_safe_options() {
        let sessions = SessionManager::in_memory(ServerConfig::default()).await.unwrap();
        let lobby = LobbyManager::in_memory(sessions.clone(), EventManager::new()).await.unwrap();
        let (tx, mut rx) = mpsc::unbounded_channel();
        sessions.register_connection(1, "127.0.0.1", tx);
        let alice = Caller { user: Some("Alice".into()), ip: "127.0.0.1".into(), connection: 1, ..Caller::default() };
        sessions.call(&alice, &req("connectUser", vec![json!("Alice"), json!(""), json!("s1")])).await;

        let Outcome::Result(tv) = lobby
            .call(
                &alice,
                &req(
                    "roomCreateTable",
                    vec![
                        json!("s1"),
                        json!(MAIN_ROOM_ID),
                        json!({
                            "name": "Safe Table",
                            "playerTypes": ["HUMAN", "COMPUTER_MAD"],
                            "freeMulligans": 2,
                            "mulliganType": "LONDON",
                            "spectatorsAllowed": false,
                            "rollbackTurnsAllowed": false,
                            "seed": 99,
                            "localAi": {"modelId": "tiny", "quant": "q8_0", "iters": 64, "buckets": 4096, "ownerUser": "Victim"},
                            "payout": {"coins": 9999},
                            "career": {"user": "Alice", "kind": "duel"},
                            "careerPayout": true,
                            "rated": true,
                            "ladder": true,
                            "queue": "ranked",
                            "format": "Standard",
                            "tournamentId": "fake-tid",
                            "tournamentMatchId": "fake-mid",
                            "matchId": "fake-match",
                            "setup": {"life": 100},
                            "prelude": {"cards": ["Black Lotus"]},
                            "noAdvice": "blocked",
                            "noPractice": "blocked",
                            "hintsLeft": 99,
                            "podBotIds": ["bot-1"],
                            "perPlayerEmblemCards": [{"cardName": "Sol Ring"}],
                            "globalEmblemCards": [{"cardName": "Mox Sapphire"}],
                        }),
                    ],
                ),
            )
            .await
        else {
            panic!("expected TableView");
        };
        assert_eq!(tv["rated"], false);
        assert_eq!(tv["spectatorsAllowed"], false);
        let tid = tv["tableId"].as_str().unwrap().to_string();
        let table = lobby.table_by_id(&tid).unwrap();
        for forbidden in [
            "payout",
            "career",
            "careerPayout",
            "rated",
            "ladder",
            "queue",
            "format",
            "tournamentId",
            "tournamentMatchId",
            "matchId",
            "setup",
            "prelude",
            "noAdvice",
            "noPractice",
            "hintsLeft",
            "podBotIds",
            "perPlayerEmblemCards",
            "globalEmblemCards",
        ] {
            assert!(table.options.get(forbidden).is_none(), "forbidden key leaked: {forbidden}");
        }

        lobby
            .call(
                &alice,
                &req(
                    "roomJoinTable",
                    vec![
                        json!("s1"),
                        json!(MAIN_ROOM_ID),
                        json!(tid),
                        json!("Alice"),
                        json!("HUMAN"),
                        json!(6),
                        json!({}),
                    ],
                ),
            )
            .await;
        lobby
            .call(
                &alice,
                &req(
                    "roomJoinTable",
                    vec![
                        json!("s1"),
                        json!(MAIN_ROOM_ID),
                        json!(tid),
                        json!("Bot"),
                        json!("COMPUTER_MAD"),
                        json!(6),
                        json!({}),
                    ],
                ),
            )
            .await;
        assert_eq!(
            lobby.call(&alice, &req("matchStart", vec![json!("s1"), json!(MAIN_ROOM_ID), json!(tid)])).await,
            Outcome::Result(json!(true))
        );
        let crate::session::PushEvent::Event(host_evt) = rx.try_recv().unwrap() else {
            panic!("expected HOST_GAME");
        };
        let data = &host_evt["data"];
        assert_eq!(data["seed"], 99);
        assert_eq!(data["freeMulligans"], 2);
        assert_eq!(data["rollbackTurns"], false);
        assert_eq!(data["mulliganKind"], "London");
        assert_eq!(data["localAi"]["ownerUser"], "Alice");
        assert!(data.get("tournamentId").is_none());
        assert!(data.get("career").is_none());
        assert!(data.get("setup").is_none());
        assert!(data.get("prelude").is_none());
        assert!(data.get("perPlayerEmblems").is_none());
        assert!(data.get("globalEmblems").is_none());
        assert!(data.get("noAdvice").is_none());
        assert!(data.get("noPractice").is_none());
        assert!(data.get("hintsLeft").is_none());
        assert_ne!(data["matchId"], "fake-match");

        // Server-launched tables with boolean noPractice/noAdvice emit string reasons for playmat-host
        let deck = json!({"cards": [{"cardName": "Mountain", "amount": 20}]});
        let (_t2, _g2) = lobby
            .create_and_start_match(
                "Alice",
                "Locked",
                "Two Player Duel",
                "Constructed - Freeform",
                json!({"noPractice": true, "noAdvice": true}),
                vec![
                    SeatLaunch { name: "Alice".into(), player_type: "HUMAN".into(), skill: 5, deck: deck.clone() },
                    SeatLaunch { name: "Bot".into(), player_type: "COMPUTER_MAD".into(), skill: 5, deck },
                ],
            )
            .unwrap();
        let mut saw_locked = false;
        while let Ok(msg) = rx.try_recv() {
            if let crate::session::PushEvent::Event(v) = msg {
                if v["method"] == "HOST_GAME"
                    && v["data"]["noPractice"].is_string()
                    && v["data"]["noAdvice"].is_string()
                {
                    saw_locked = true;
                }
            }
        }
        assert!(saw_locked, "boolean noPractice/noAdvice should become strings in HOST_GAME");
    }

    #[tokio::test]
    async fn security_join_table_enforces_name_owner_ai_password_and_no_duplicates() {
        let sessions = SessionManager::in_memory(ServerConfig::default()).await.unwrap();
        let lobby = LobbyManager::in_memory(sessions.clone(), EventManager::new()).await.unwrap();
        let (tx1, _rx1) = mpsc::unbounded_channel();
        let (tx2, _rx2) = mpsc::unbounded_channel();
        sessions.register_connection(1, "127.0.0.1", tx1);
        sessions.register_connection(2, "127.0.0.2", tx2);
        let alice = Caller { user: Some("Alice".into()), ip: "127.0.0.1".into(), connection: 1, ..Caller::default() };
        let bob = Caller { user: Some("Bob".into()), ip: "127.0.0.2".into(), connection: 2, ..Caller::default() };
        sessions.call(&alice, &req("connectUser", vec![json!("Alice"), json!(""), json!("s1")])).await;
        sessions.call(&bob, &req("connectUser", vec![json!("Bob"), json!(""), json!("s2")])).await;

        let Outcome::Result(tv) = lobby
            .call(
                &alice,
                &req(
                    "roomCreateTable",
                    vec![
                        json!("s1"),
                        json!(MAIN_ROOM_ID),
                        json!({"name": "PW Table", "password": "secret", "playerTypes": ["HUMAN", "HUMAN"]}),
                    ],
                ),
            )
            .await
        else {
            panic!("expected TableView");
        };
        let tid = tv["tableId"].as_str().unwrap().to_string();

        // Non-owner cannot bypass password with AI seat or wrong password
        assert!(matches!(
            lobby
                .call(
                    &bob,
                    &req(
                        "roomJoinTable",
                        vec![
                            json!("s2"),
                            json!(MAIN_ROOM_ID),
                            json!(tid),
                            json!("Bot"),
                            json!("COMPUTER_MAD"),
                            json!(6),
                            json!({}),
                            json!("")
                        ],
                    ),
                )
                .await,
            Outcome::Error { code: NOT_AUTHORIZED, .. }
        ));
        assert!(matches!(
            lobby
                .call(
                    &bob,
                    &req(
                        "roomJoinTable",
                        vec![
                            json!("s2"),
                            json!(MAIN_ROOM_ID),
                            json!(tid),
                            json!("Bot"),
                            json!("COMPUTER_MAD"),
                            json!(6),
                            json!({}),
                            json!("secret")
                        ],
                    ),
                )
                .await,
            Outcome::Error { code: NOT_AUTHORIZED, .. }
        ));
        // Unknown player type rejected
        assert!(matches!(
            lobby
                .call(
                    &alice,
                    &req(
                        "roomJoinTable",
                        vec![
                            json!("s1"),
                            json!(MAIN_ROOM_ID),
                            json!(tid),
                            json!("Alice"),
                            json!("SPECTATOR"),
                            json!(6),
                            json!({})
                        ],
                    ),
                )
                .await,
            Outcome::Error { code: INVALID_PARAMS, .. }
        ));
        // Human seat name spoof forced to caller_user ("Bob")
        assert_eq!(
            lobby
                .call(
                    &bob,
                    &req(
                        "roomJoinTable",
                        vec![
                            json!("s2"),
                            json!(MAIN_ROOM_ID),
                            json!(tid),
                            json!("Alice"),
                            json!("HUMAN"),
                            json!(6),
                            json!({}),
                            json!("secret")
                        ],
                    ),
                )
                .await,
            Outcome::Result(json!(true))
        );
        let t = lobby.table_by_id(&tid).unwrap();
        assert_eq!(t.seats[0].player_name.as_deref(), Some("Bob"));
        // Duplicate human join rejected
        assert!(matches!(
            lobby
                .call(
                    &bob,
                    &req(
                        "roomJoinTable",
                        vec![
                            json!("s2"),
                            json!(MAIN_ROOM_ID),
                            json!(tid),
                            json!("Bob"),
                            json!("HUMAN"),
                            json!(6),
                            json!({}),
                            json!("secret")
                        ],
                    ),
                )
                .await,
            Outcome::Error { code: INVALID_PARAMS, .. }
        ));
    }

    #[tokio::test]
    async fn security_watch_table_and_chat_join_enforce_policies() {
        let sessions = SessionManager::in_memory(ServerConfig::default()).await.unwrap();
        let events = EventManager::new();
        let lobby = LobbyManager::in_memory(sessions.clone(), events.clone()).await.unwrap();
        let (tx1, _rx1) = mpsc::unbounded_channel();
        let (tx2, _rx2) = mpsc::unbounded_channel();
        sessions.register_connection(1, "127.0.0.1", tx1);
        sessions.register_connection(2, "127.0.0.2", tx2);
        let alice = Caller { user: Some("Alice".into()), ip: "127.0.0.1".into(), connection: 1, ..Caller::default() };
        let bob = Caller { user: Some("Bob".into()), ip: "127.0.0.2".into(), connection: 2, ..Caller::default() };
        sessions.call(&alice, &req("connectUser", vec![json!("Alice"), json!(""), json!("s1")])).await;
        sessions.call(&bob, &req("connectUser", vec![json!("Bob"), json!(""), json!("s2")])).await;

        // No-spectator table rejects Bob on both watch and chatJoin, allows Alice
        let Outcome::Result(tv_closed) = lobby
            .call(
                &alice,
                &req(
                    "roomCreateTable",
                    vec![json!("s1"), json!(MAIN_ROOM_ID), json!({"name": "Closed", "spectatorsAllowed": false})],
                ),
            )
            .await
        else {
            panic!("expected TableView");
        };
        let tid_closed = tv_closed["tableId"].as_str().unwrap().to_string();
        let chat_closed = tv_closed["chatId"].as_str().unwrap().to_string();
        assert!(matches!(
            lobby.call(&bob, &req("roomWatchTable", vec![json!("s2"), json!(MAIN_ROOM_ID), json!(tid_closed)])).await,
            Outcome::Error { code: NOT_AUTHORIZED, .. }
        ));
        assert!(matches!(
            lobby.call(&bob, &req("chatJoin", vec![json!(chat_closed), json!("s2")])).await,
            Outcome::Error { code: NOT_AUTHORIZED, .. }
        ));
        assert_eq!(
            lobby.call(&alice, &req("chatJoin", vec![json!(chat_closed), json!("s1")])).await,
            Outcome::Result(json!(true))
        );

        // Passworded table rejects chatJoin until verified watch with password
        let Outcome::Result(tv_pw) = lobby
            .call(
                &alice,
                &req(
                    "roomCreateTable",
                    vec![json!("s1"), json!(MAIN_ROOM_ID), json!({"name": "PW", "password": "pw"})],
                ),
            )
            .await
        else {
            panic!("expected TableView");
        };
        let tid_pw = tv_pw["tableId"].as_str().unwrap().to_string();
        let chat_pw = tv_pw["chatId"].as_str().unwrap().to_string();
        assert!(matches!(
            lobby.call(&bob, &req("chatJoin", vec![json!(chat_pw), json!("s2")])).await,
            Outcome::Error { code: NOT_AUTHORIZED, .. }
        ));
        assert_eq!(
            lobby
                .call(&bob, &req("roomWatchTable", vec![json!("s2"), json!(MAIN_ROOM_ID), json!(tid_pw), json!("pw")]))
                .await,
            Outcome::Result(json!(true))
        );
        assert_eq!(
            lobby.call(&bob, &req("chatJoin", vec![json!(chat_pw), json!("s2")])).await,
            Outcome::Result(json!(true))
        );

        // Unknown chat room rejected
        assert!(matches!(
            lobby.call(&bob, &req("chatJoin", vec![json!("bogus-chat-room"), json!("s2")])).await,
            Outcome::Error { code: NOT_AUTHORIZED, .. }
        ));

        // Passworded tournament chat rejects non-members, allows members
        let tview = events.create_tournament("Alice", MAIN_ROOM_ID, &json!({"name": "Private", "password": "tpass"}));
        let tid = tview["tournamentId"].as_str().unwrap();
        let tchat = events.tournament_chat_id(tid).unwrap();
        assert!(matches!(
            lobby.call(&bob, &req("chatJoin", vec![json!(tchat), json!("s2")])).await,
            Outcome::Error { code: NOT_AUTHORIZED, .. }
        ));
        assert_eq!(
            lobby.call(&alice, &req("chatJoin", vec![json!(tchat), json!("s1")])).await,
            Outcome::Result(json!(true))
        );
    }

    #[tokio::test]
    async fn pass2_table_guards_sideboarding_pool_chat_cap_and_directory() {
        let sessions =
            SessionManager::in_memory(ServerConfig { accounts: true, ..ServerConfig::default() }).await.unwrap();
        let lobby = LobbyManager::in_memory(sessions.clone(), EventManager::new()).await.unwrap();
        let (tx_a, mut rx_a) = mpsc::unbounded_channel();
        let (tx_b, mut rx_b) = mpsc::unbounded_channel();
        let (tx_e, _rx_e) = mpsc::unbounded_channel();
        sessions.register_connection(1, "127.0.0.1", tx_a);
        sessions.register_connection(2, "127.0.0.2", tx_b);
        sessions.register_connection(3, "127.0.0.3", tx_e);
        let alice = Caller { user: Some("Alice".into()), ip: "127.0.0.1".into(), connection: 1, ..Caller::default() };
        let bob = Caller { user: Some("Bob".into()), ip: "127.0.0.2".into(), connection: 2, ..Caller::default() };
        let eve = Caller { user: Some("Eve".into()), ip: "127.0.0.3".into(), connection: 3, ..Caller::default() };
        for (caller, sid, name, email) in [
            (&alice, "s1", "Alice", "alice@example.com"),
            (&bob, "s2", "Bob", "bob@example.com"),
            (&eve, "s3", "Eve", "eve@example.com"),
        ] {
            assert_eq!(
                sessions
                    .call(
                        caller,
                        &req("authRegister", vec![json!(sid), json!(name), json!("password123"), json!(email)])
                    )
                    .await,
                Outcome::Result(json!(true))
            );
            assert_eq!(
                sessions.call(caller, &req("connectUser", vec![json!(name), json!("password123"), json!(sid)])).await,
                Outcome::Result(json!(true))
            );
        }

        // #21: chat length cap + HTML escaping
        let too_long = "x".repeat(MAX_CHAT_MESSAGE_CHARS + 1);
        assert!(matches!(
            lobby
                .call(&alice, &req("chatSendMessage", vec![json!(MAIN_ROOM_CHAT_ID), json!("Alice"), json!(too_long)]))
                .await,
            Outcome::Error { code: INVALID_PARAMS, .. }
        ));
        let long_whisper = format!("/w Bob {}", "y".repeat(MAX_CHAT_MESSAGE_CHARS));
        assert!(matches!(
            lobby
                .call(
                    &alice,
                    &req("chatSendMessage", vec![json!(MAIN_ROOM_CHAT_ID), json!("Alice"), json!(long_whisper)])
                )
                .await,
            Outcome::Error { code: INVALID_PARAMS, .. }
        ));
        lobby.call(&bob, &req("chatJoin", vec![json!(MAIN_ROOM_CHAT_ID), json!("s2")])).await;
        assert_eq!(
            lobby
                .call(
                    &alice,
                    &req("chatSendMessage", vec![json!(MAIN_ROOM_CHAT_ID), json!("Alice"), json!("<b>hi</b> & 'yo'")])
                )
                .await,
            Outcome::Result(json!(true))
        );
        let mut saw_escaped = false;
        while let Ok(msg) = rx_b.try_recv() {
            if let crate::session::PushEvent::Event(v) = msg {
                if v["method"] == "CHATMESSAGE" {
                    assert_eq!(v["data"]["message"], "&lt;b&gt;hi&lt;/b&gt; &amp; &#39;yo&#39;");
                    saw_escaped = true;
                }
            }
        }
        assert!(saw_escaped);

        // #28a: hidden user omitted from playerDirectory for non-staff
        lobby.call(&bob, &req("presenceSet", vec![json!("hidden")])).await;
        let Outcome::Result(dir) = lobby.call(&alice, &req("playerDirectory", vec![json!(""), json!(0)])).await else {
            panic!("expected directory");
        };
        let names: Vec<&str> = dir["players"].as_array().unwrap().iter().filter_map(|p| p["name"].as_str()).collect();
        assert!(!names.contains(&"Bob"));
        assert!(names.contains(&"Alice"));

        // #11b & #17: system-managed competitive Bo3 table lifecycle
        let deck_a = json!({"cards": [{"cardName": "Mountain", "amount": 20}], "sideboard": [{"cardName": "Pyroblast", "amount": 2}]});
        let deck_b = json!({"cards": [{"cardName": "Island", "amount": 20}], "sideboard": [{"cardName": "Hydroblast", "amount": 2}]});
        let (tid, gid1) = lobby
            .create_and_start_match(
                "Alice",
                "Ranked Bo3",
                "Two Player Duel",
                "Constructed - Legacy",
                json!({"winsNeeded": 2, "rated": true, "ladder": true}),
                vec![
                    SeatLaunch { name: "Alice".into(), player_type: "HUMAN".into(), skill: 5, deck: deck_a.clone() },
                    SeatLaunch { name: "Bob".into(), player_type: "HUMAN".into(), skill: 5, deck: deck_b.clone() },
                ],
            )
            .unwrap();
        while rx_a.try_recv().is_ok() {}

        // Non-admin cannot remove active/competitive table, swap seats, or restart via matchStart
        assert!(matches!(
            lobby.call(&alice, &req("tableRemove", vec![json!("s1"), json!(MAIN_ROOM_ID), json!(tid)])).await,
            Outcome::Error { code: NOT_AUTHORIZED, .. }
        ));
        assert!(matches!(
            lobby
                .call(
                    &alice,
                    &req("tableSwapSeats", vec![json!("s1"), json!(MAIN_ROOM_ID), json!(tid), json!(0), json!(1)])
                )
                .await,
            Outcome::Error { code: INVALID_PARAMS, .. }
        ));
        assert!(matches!(
            lobby.call(&alice, &req("matchStart", vec![json!("s1"), json!(MAIN_ROOM_ID), json!(tid)])).await,
            Outcome::Error { code: NOT_AUTHORIZED, .. }
        ));

        // Leaving during DUELING does not clear seated player or deck
        lobby.call(&bob, &req("roomLeaveTableOrTournament", vec![json!("s2"), json!(MAIN_ROOM_ID), json!(tid)])).await;
        let t_duel = lobby.table_by_id(&tid).unwrap();
        assert_eq!(t_duel.seats[1].player_name.as_deref(), Some("Bob"));
        assert!(t_duel.seats[1].deck.is_some());

        // Non-seated Eve cannot deckSave or deckSubmit
        assert!(matches!(
            lobby.call(&eve, &req("deckSave", vec![json!("s3"), json!(tid), deck_a.clone()])).await,
            Outcome::Error { code: NOT_AUTHORIZED, .. }
        ));
        assert!(matches!(
            lobby.call(&eve, &req("deckSubmit", vec![json!("s3"), json!(tid), deck_a.clone()])).await,
            Outcome::Error { code: NOT_AUTHORIZED, .. }
        ));

        // End Game 1 -> SIDEBOARDING: sideboarding_competitive_info reports forfeit details
        let out1 = lobby.record_game_result(&gid1, Some("Alice"), "over", 5, None, &[]).await.unwrap();
        assert!(!out1.match_over);
        assert!(lobby.sideboarding_competitive_info(&tid, "Eve").is_none());
        let (opts, seats, winner) = lobby.sideboarding_competitive_info(&tid, "Bob").unwrap();
        assert_eq!(opts["rated"], true);
        assert_eq!(seats, vec!["Alice".to_string(), "Bob".to_string()]);
        assert_eq!(winner, "Alice");

        // Swapping in a card not in Game 1 pool during SIDEBOARDING is rejected
        let cheat_deck = json!({"cards": [{"cardName": "Black Lotus", "amount": 20}], "sideboard": [{"cardName": "Pyroblast", "amount": 2}]});
        assert!(matches!(
            lobby.call(&alice, &req("deckSubmit", vec![json!("s1"), json!(tid), cheat_deck])).await,
            Outcome::Error { code: INVALID_PARAMS, .. }
        ));
        // Valid sideboard swap (exact same multiset) succeeds
        let swapped = json!({"cards": [{"cardName": "Mountain", "amount": 18}, {"cardName": "Pyroblast", "amount": 2}], "sideboard": [{"cardName": "Mountain", "amount": 2}]});
        assert_eq!(
            lobby.call(&alice, &req("deckSubmit", vec![json!("s1"), json!(tid), swapped])).await,
            Outcome::Result(json!(true))
        );

        // #22a: extract_cards_and_printings caps total expanded cards at MAX_CARDS_PER_DECK
        let huge_items: Vec<Value> = (0..40).map(|i| json!({"cardName": format!("Card {i}"), "amount": 100})).collect();
        let (expanded, _) = extract_cards_and_printings(Some(&json!({"cards": huge_items})), "cards");
        assert_eq!(expanded.len(), crate::validate::MAX_CARDS_PER_DECK);

        // warm_from_decks extracts unique { name, setCode, cardNumber } from main + sideboard
        let d1 = json!({
            "cards": [
                {"cardName": "Lightning Bolt", "setCode": "STA", "cardNumber": "42", "amount": 4},
                {"cardName": "Lightning Bolt", "setCode": "STA", "cardNumber": "42", "amount": 1},
                {"cardName": "Mountain", "amount": 20}
            ],
            "sideboard": [
                {"cardName": "Smash to Smithereens", "setCode": "ORI", "cardNumber": "163", "amount": 2}
            ]
        });
        let warm = warm_from_decks([&d1]);
        assert_eq!(warm.len(), 3);
        assert_eq!(warm[0], json!({"name": "Lightning Bolt", "setCode": "STA", "cardNumber": "42"}));
        assert_eq!(warm[1], json!({"name": "Mountain"}));
        assert_eq!(warm[2], json!({"name": "Smash to Smithereens", "setCode": "ORI", "cardNumber": "163"}));
    }

    #[tokio::test]
    async fn bot_looks_pacing_and_base_deck_reset_on_ai_seats() {
        let sessions = SessionManager::in_memory(ServerConfig::default()).await.unwrap();
        let lobby = LobbyManager::in_memory(sessions.clone(), EventManager::new()).await.unwrap();
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        sessions.register_connection(1, "127.0.0.1", tx);
        let alice = Caller { user: Some("Alice".into()), ip: "127.0.0.1".into(), connection: 1, ..Caller::default() };
        sessions.call(&alice, &req("connectUser", vec![json!("Alice"), json!(""), json!("s1")])).await;

        let human_deck = json!({"cards": [{"name": "Mountain", "count": 60}], "sideboard": []});
        let bot_base =
            json!({"cards": [{"name": "Island", "count": 60}], "sideboard": [{"name": "Negate", "count": 4}]});
        let options = json!({
            "winsNeeded": 2,
            "botPacing": "fast",
            "smartConcede": true,
            "botEmotes": true,
            "aiPlaybook": "uw-control",
            "botLooks": {
                "BotPilot": {
                    "avatarId": 0,
                    "avatar": "jace",
                    "sleeve": "azure",
                    "playmat": "island",
                    "cloth": "slate",
                    "frame": "gold",
                    "title": "Archmage",
                    "level": 24,
                }
            }
        });
        let (tid, gid) = lobby
            .create_and_start_match(
                "Alice",
                "Ranked Bo3",
                "Two Player Duel",
                "Constructed - Standard",
                options,
                vec![
                    SeatLaunch { name: "Alice".into(), player_type: "HUMAN".into(), skill: 6, deck: human_deck },
                    SeatLaunch {
                        name: "BotPilot".into(),
                        player_type: "COMPUTER_MAD".into(),
                        skill: 5,
                        deck: bot_base.clone(),
                    },
                ],
            )
            .expect("launch");

        let mut evts = Vec::new();
        while let Ok(ev) = rx.try_recv() {
            if let crate::session::PushEvent::Event(v) = ev {
                evts.push(v);
            }
        }
        let host = evts.iter().find(|e| e["method"] == "HOST_GAME").expect("HOST_GAME");
        assert_eq!(host["objectId"], gid);
        assert_eq!(host["data"]["botPacing"], "fast");
        assert_eq!(host["data"]["smartConcede"], true);
        assert_eq!(host["data"]["botEmotes"], true);
        assert_eq!(host["data"]["aiPlaybook"], "uw-control");
        assert_eq!(host["data"]["seats"][1]["userData"]["avatar"], "jace");
        assert_eq!(host["data"]["seats"][1]["userData"]["level"], 24);

        // Mutate AI deck once, then reset again: callback must always receive original immutable base_deck
        let mutated = json!({"cards": [{"name": "Island", "count": 56}, {"name": "Negate", "count": 4}], "sideboard": [{"name": "Island", "count": 4}]});
        let n1 = lobby.reset_and_update_ai_decks(&tid, |_idx, base, _opts| {
            assert_eq!(base, &bot_base);
            Some(mutated.clone())
        });
        assert_eq!(n1, 1);
        let n2 = lobby.reset_and_update_ai_decks(&tid, |_idx, base, _opts| {
            assert_eq!(base, &bot_base, "Game 3 must still see immutable Game 1 base_deck");
            Some(base.clone())
        });
        assert_eq!(n2, 1);
    }

    #[tokio::test]
    async fn horde_challenge_victory_marks_end_game_info_won_when_player_later_dies() {
        let sessions = SessionManager::in_memory(ServerConfig::default()).await.unwrap();
        let events = EventManager::new();
        let lobby = LobbyManager::in_memory(sessions.clone(), events).await.unwrap();

        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        sessions.register_connection(712, "127.0.0.1", tx);
        let alice = Caller { user: Some("Alice".into()), ip: "127.0.0.1".into(), connection: 712, ..Caller::default() };
        sessions.call(&alice, &req("connectUser", vec![json!("Alice"), json!(""), json!("s712")])).await;

        let deck = json!({"cards": [{"name": "Forest", "count": 60}], "sideboard": []});
        let (_tid, gid) = lobby
            .create_and_start_match(
                "Alice",
                "Horde: Goblin Rush",
                "Two Player Duel",
                "Constructed - Freeform",
                json!({}),
                vec![
                    SeatLaunch { name: "Alice".into(), player_type: "HUMAN".into(), skill: 6, deck: deck.clone() },
                    SeatLaunch { name: "Goblin Rush".into(), player_type: "COMPUTER_MAD".into(), skill: 3, deck },
                ],
            )
            .expect("launch horde");
        while rx.try_recv().is_ok() {}

        let summary = json!({
            "hordeTurns": 9,
            "hordeGoal": 7,
            "challengeWon": true,
            "playerDied": true,
        });
        lobby.record_game_result_with_summary(&gid, Some("Alice"), "over", 18, None, &[], Some(&summary)).await;

        let mut end_info = None;
        while let Ok(crate::session::PushEvent::Event(ev)) = rx.try_recv() {
            if ev["method"] == "END_GAME_INFO" {
                end_info = Some(ev);
            }
        }
        let data = &end_info.expect("END_GAME_INFO")["data"];
        assert_eq!(data["won"], json!(true));
        assert_eq!(data["challengeWon"], json!(true));
        assert_eq!(data["hordeTurns"], json!(9));
        assert_eq!(data["hordeGoal"], json!(7));
        assert_eq!(data["playerDied"], json!(true));
        assert_eq!(data["matchInfo"], json!("Challenge Victory!"));
        assert!(
            data["gameInfo"]
                .as_str()
                .unwrap()
                .contains("Challenge Victory! You survived 9 of the horde's turns (goal: 7)."),
            "unexpected gameInfo: {}",
            data["gameInfo"]
        );
    }
}
