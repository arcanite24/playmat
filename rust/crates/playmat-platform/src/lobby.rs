//! Stage 3B: Lobby rooms, tables, seats, match launching, sideboarding, chat,
//! presence (`db/web_presence.db`), finished match records (`db/table_record.db`),
//! player stats (`db/user_stats.db`), and the 26 `Lobby` RPCs.

use crate::event::EventManager;
use crate::session::{now_ms, SessionManager};
use playmat_protocol::handlers::Caller;
use playmat_protocol::jsonrpc::{
    Outcome, Request, INTERNAL_ERROR, INVALID_PARAMS, METHOD_NOT_FOUND, NOT_AUTHORIZED,
};
use serde_json::{json, Value};
use sqlx::sqlite::{SqliteConnectOptions, SqlitePool, SqlitePoolOptions};
use sqlx::Row;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tracing::{info, warn};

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

#[derive(Debug, Clone)]
pub struct TableSeat {
    pub index: usize,
    pub player_name: Option<String>,
    pub player_type: String,
    pub skill: i64,
    pub deck: Option<Value>,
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
                json!({
                    "seatNumber": s.index,
                    "playerName": s.player_name,
                    "playerType": s.player_type,
                    "skill": s.skill,
                })
            })
            .collect();
        let games: Vec<String> = self.game_id.iter().cloned().collect();
        let filled = self.seats.iter().filter(|s| s.player_name.is_some()).count();
        json!({
            "tableId": self.table_id,
            "roomId": self.room_id,
            "name": self.name,
            "controllerName": self.owner,
            "gameType": self.game_type,
            "deckType": self.deck_type,
            "tableState": self.state,
            "tableStateText": self.state,
            "isPasswordProtected": !self.password.is_empty(),
            "seats": seat_views,
            "seatsCount": self.seats.len(),
            "filledSeats": filled,
            "games": games,
            "createTime": self.created_at,
            "tournament": false,
            "chatId": self.chat_id,
        })
    }
}

#[derive(Debug, Clone)]
pub struct FinishedMatch {
    pub table_id: String,
    pub name: String,
    pub game_type: String,
    pub deck_type: String,
    pub players: String,
    pub result: String,
    pub start_time: i64,
    pub end_time: i64,
}

impl FinishedMatch {
    pub fn to_view(&self) -> Value {
        json!({
            "matchId": self.table_id,
            "name": self.name,
            "gameType": self.game_type,
            "deckType": self.deck_type,
            "players": self.players,
            "result": self.result,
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
        chats.insert(
            MAIN_ROOM_CHAT_ID.to_string(),
            ChatRoom { members: HashSet::new(), history: Vec::new() },
        );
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
            SqliteConnectOptions::new()
                .filename(p)
                .create_if_missing(true)
                .busy_timeout(Duration::from_secs(10))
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
        Ok(Arc::new(Self {
            sessions,
            events,
            presence_db,
            records_db,
            stats_db,
            state: Mutex::new(LobbyState::new()),
        }))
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

    pub async fn record_finished_match(&self, game_id: &str, winner: Option<&str>, reason: &str) {
        let entry = {
            let mut st = self.state.lock().unwrap();
            let tid = st.game_to_table.remove(game_id);
            tid.and_then(|t| st.tables.remove(&t))
        };
        let Some(table) = entry else { return };
        let players: Vec<String> = table
            .seats
            .iter()
            .filter_map(|s| s.player_name.clone())
            .collect();
        let players_str = players.join(", ");
        let result = match winner {
            Some(w) if !w.is_empty() => format!("{w} won ({reason})"),
            _ => reason.to_string(),
        };
        let now = now_ms();
        let fm = FinishedMatch {
            table_id: table.table_id.clone(),
            name: table.name.clone(),
            game_type: table.game_type.clone(),
            deck_type: table.deck_type.clone(),
            players: players_str.clone(),
            result: result.clone(),
            start_time: table.created_at,
            end_time: now,
        };
        {
            let mut st = self.state.lock().unwrap();
            st.finished.insert(0, fm);
            if st.finished.len() > 200 {
                st.finished.truncate(200);
            }
        }
        let _ = sqlx::query(
            "INSERT INTO `table_record` (`tableId`, `name`, `gameType`, `deckType`, `players`, `result`, `startTime`, `endTime`) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&table.table_id)
        .bind(&table.name)
        .bind(&table.game_type)
        .bind(&table.deck_type)
        .bind(&players_str)
        .bind(&result)
        .bind(table.created_at)
        .bind(now)
        .execute(&self.records_db)
        .await;
        for p in &players {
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
        self.state
            .lock()
            .unwrap()
            .presence_cache
            .insert(user.to_lowercase(), st.clone());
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
                "gameInfo": s.playing,
                "pingInfo": "",
                "matches": 0,
                "generalRating": 1500,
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
        if let Err(e) = sqlx::query(
            "INSERT OR REPLACE INTO `web_presence` (`name`, `status`, `updatedAt`) VALUES (?, ?, ?)",
        )
        .bind(user)
        .bind(&status)
        .bind(now_ms())
        .execute(&self.presence_db)
        .await
        {
            warn!("presenceSet failed: {e}");
            return Outcome::error(INTERNAL_ERROR, "Could not store presence");
        }
        self.state
            .lock()
            .unwrap()
            .presence_cache
            .insert(user.to_lowercase(), status.clone());
        Outcome::Result(json!({"status": status}))
    }

    async fn rpc_player_directory(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let Some(viewer) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let query = params.first().and_then(Value::as_str).unwrap_or("").trim().to_lowercase();
        let offset = params.get(1).and_then(Value::as_i64).unwrap_or(0).max(0) as usize;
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
            let visible_online = st != "hidden" || is_staff || viewer.eq_ignore_ascii_case(&s.user_name);
            players.push(json!({
                "name": s.user_name,
                "online": visible_online,
                "status": if visible_online { st } else { "offline".into() },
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
        let mem: Vec<Value> = self
            .state
            .lock()
            .unwrap()
            .finished
            .iter()
            .take(50)
            .map(FinishedMatch::to_view)
            .collect();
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
                json!({
                    "matchId": r.try_get::<String, _>(0).unwrap_or_default(),
                    "name": r.try_get::<String, _>(1).unwrap_or_default(),
                    "gameType": r.try_get::<String, _>(2).unwrap_or_default(),
                    "deckType": r.try_get::<String, _>(3).unwrap_or_default(),
                    "players": r.try_get::<String, _>(4).unwrap_or_default(),
                    "result": r.try_get::<String, _>(5).unwrap_or_default(),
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
        let room_id = params
            .get(1)
            .and_then(Value::as_str)
            .unwrap_or(MAIN_ROOM_ID)
            .to_string();
        let options = params.get(2).cloned().unwrap_or_else(|| json!({}));
        let name = options
            .get("name")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("Match")
            .to_string();
        let game_type = options
            .get("gameType")
            .and_then(Value::as_str)
            .unwrap_or("Two Player Duel")
            .to_string();
        let deck_type = options
            .get("deckType")
            .and_then(Value::as_str)
            .unwrap_or("Constructed - Standard")
            .to_string();
        let password = options
            .get("password")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let num_seats = options
            .get("playerTypes")
            .and_then(Value::as_array)
            .map(|a| a.len())
            .or_else(|| options.get("numPlayers").and_then(Value::as_u64).map(|n| n as usize))
            .unwrap_or_else(|| if game_type.contains("Commander") || game_type.contains("Free For All") { 4 } else { 2 })
            .clamp(2, 8);
        let player_types: Vec<String> = options
            .get("playerTypes")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .map(|v| v.as_str().unwrap_or("Human").to_string())
                    .collect()
            })
            .unwrap_or_else(|| vec!["Human".into(); num_seats]);

        let table_id = uuid::Uuid::new_v4().to_string();
        let chat_id = uuid::Uuid::new_v4().to_string();
        let seats = (0..num_seats)
            .map(|i| TableSeat {
                index: i,
                player_name: None,
                player_type: player_types.get(i).cloned().unwrap_or_else(|| "Human".into()),
                skill: 6,
                deck: None,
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
        let name = params.get(3).and_then(Value::as_str).unwrap_or(caller_user).to_string();
        let player_type = params.get(4).and_then(Value::as_str).unwrap_or("Human").to_string();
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
        let is_ai = player_type.to_lowercase().contains("computer") || player_type.to_lowercase().contains("ai");
        if !is_ai && !table.password.is_empty() && table.password != password && !table.owner.eq_ignore_ascii_case(caller_user) {
            return Outcome::error(NOT_AUTHORIZED, "Wrong table password");
        }
        let Some(seat) = table.seats.iter_mut().find(|s| s.player_name.is_none()) else {
            return Outcome::Result(Value::Bool(false));
        };
        seat.player_name = Some(name.clone());
        seat.player_type = player_type;
        seat.skill = skill;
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
        {
            let mut st = self.state.lock().unwrap();
            if let Some(table) = st.tables.get_mut(table_id) {
                found = true;
                for s in &mut table.seats {
                    if s.player_name.as_deref().is_some_and(|n| n.eq_ignore_ascii_case(user)) {
                        s.player_name = None;
                        s.deck = None;
                    }
                }
                if table.state == "READY_TO_START" {
                    table.state = "WAITING".into();
                }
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
        let mut st = self.state.lock().unwrap();
        let Some(table) = st.tables.get_mut(table_id) else {
            return Outcome::Result(Value::Bool(false));
        };
        table.watchers.insert(user.to_string());
        if let Some(gid) = &table.game_id {
            self.sessions.push_to_user(
                user,
                json!({
                    "method": "START_GAME",
                    "objectId": gid,
                    "data": {"gameId": gid, "watching": true},
                }),
            );
        }
        Outcome::Result(Value::Bool(true))
    }

    fn rpc_match_start(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let table_id = params.get(2).and_then(Value::as_str).unwrap_or("");
        let (game_id, host_event, humans, table_name) = {
            let mut st = self.state.lock().unwrap();
            let Some(table) = st.tables.get_mut(table_id) else {
                return Outcome::error(INVALID_PARAMS, "Table not found");
            };
            if !table.owner.eq_ignore_ascii_case(user) {
                return Outcome::error(NOT_AUTHORIZED, "Only the table owner can start the match");
            }
            if !table.seats.iter().all(|s| s.player_name.is_some()) {
                return Outcome::error(INVALID_PARAMS, "Not all seats are filled");
            }
            let game_id = uuid::Uuid::new_v4().to_string();
            let match_id = uuid::Uuid::new_v4().to_string();
            table.match_id = Some(match_id);
            table.game_id = Some(game_id.clone());
            table.state = "DUELING".into();

            let mut players_json = Vec::new();
            let mut humans = Vec::new();
            for seat in &table.seats {
                let pname = seat.player_name.clone().unwrap_or_else(|| format!("Seat {}", seat.index + 1));
                let pid = uuid::Uuid::new_v4().to_string();
                let is_ai = seat.player_type.to_lowercase().contains("computer")
                    || seat.player_type.to_lowercase().contains("ai");
                if !is_ai {
                    humans.push((pname.clone(), pid.clone()));
                }
                let deck_cards = extract_card_names(seat.deck.as_ref(), "cards");
                let side_cards = extract_card_names(seat.deck.as_ref(), "sideboard");
                players_json.push(json!({
                    "id": pid,
                    "name": pname,
                    "ai": is_ai,
                    "skill": seat.skill,
                    "cards": deck_cards,
                    "sideboard": side_cards,
                }));
            }
            let seed = (now_ms() as u64) ^ 0x517cc1b727220a95;
            let host_event = json!({
                "method": "HOST_GAME",
                "objectId": game_id,
                "data": {
                    "token": uuid::Uuid::new_v4().to_string(),
                    "seed": seed as i64,
                    "gameType": table.game_type,
                    "players": players_json,
                }
            });
            let tname = table.name.clone();
            let tid_owned = table.table_id.clone();
            st.game_to_table.insert(game_id.clone(), tid_owned);
            (game_id, host_event, humans, tname)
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
                        "gameType": table_name,
                    }
                }),
            );
        }
        info!("LobbyManager started match table={table_id} game={game_id}");
        Outcome::Result(Value::Bool(true))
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
        let is_owner = st
            .tables
            .get(table_id)
            .is_some_and(|t| t.owner.eq_ignore_ascii_case(user));
        Outcome::Result(Value::Bool(is_owner))
    }

    fn rpc_deck_submit(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let table_id = params.get(1).and_then(Value::as_str).unwrap_or("");
        let deck = params.get(2).cloned().unwrap_or_else(|| json!({}));
        // Route into EventManager if this table belongs to a tournament in construction
        let main_names = extract_card_names(Some(&deck), "cards");
        let side_names = extract_card_names(Some(&deck), "sideboard");
        if matches!(
            self.events.submit_limited_deck(table_id, user, &main_names, &side_names),
            Ok(true)
        ) {
            return Outcome::Result(Value::Bool(true));
        }
        let mut st = self.state.lock().unwrap();
        if let Some(table) = st.tables.get_mut(table_id) {
            for seat in &mut table.seats {
                if seat.player_name.as_deref().is_some_and(|n| n.eq_ignore_ascii_case(user)) {
                    seat.deck = Some(deck.clone());
                }
            }
            table.saved_decks.insert(user.to_lowercase(), deck);
            return Outcome::Result(Value::Bool(true));
        }
        Outcome::Result(Value::Bool(false))
    }

    fn rpc_deck_save(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let table_id = params.get(1).and_then(Value::as_str).unwrap_or("");
        let deck = params.get(2).cloned().unwrap_or_else(|| json!({}));
        let mut st = self.state.lock().unwrap();
        if let Some(table) = st.tables.get_mut(table_id) {
            table.saved_decks.insert(user.to_lowercase(), deck);
        }
        Outcome::Result(Value::Bool(true))
    }

    fn rpc_chat_join(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Log in first");
        };
        let chat_id = params.first().and_then(Value::as_str).unwrap_or(MAIN_ROOM_CHAT_ID);
        let mut st = self.state.lock().unwrap();
        let room = st
            .chats
            .entry(chat_id.to_string())
            .or_insert_with(|| ChatRoom { members: HashSet::new(), history: Vec::new() });
        room.members.insert(user.to_string());
        Outcome::Result(Value::Bool(true))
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
                    "message": message,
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
                .filter(|m| {
                    !st.ignored
                        .get(&m.to_lowercase())
                        .is_some_and(|set| set.contains(&user_lc))
                })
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
        let chat = st
            .tables
            .get(tid)
            .map(|t| Value::String(t.chat_id.clone()))
            .unwrap_or(Value::Null);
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

fn extract_card_names(deck: Option<&Value>, field: &str) -> Vec<String> {
    let Some(arr) = deck.and_then(|d| d.get(field)).and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut names = Vec::new();
    for item in arr {
        if let Some(s) = item.as_str() {
            names.push(s.to_string());
        } else if let Some(name) = item.get("cardName").or_else(|| item.get("name")).and_then(Value::as_str) {
            let qty = item.get("quantity").and_then(Value::as_u64).unwrap_or(1) as usize;
            for _ in 0..qty.min(100) {
                names.push(name.to_string());
            }
        }
    }
    names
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
        sessions
            .call(&alice, &req("connectUser", vec![json!("Alice"), json!(""), json!("s1")]))
            .await;
        sessions
            .call(&bob, &req("connectUser", vec![json!("Bob"), json!(""), json!("s2")]))
            .await;

        // Presence hidden hides Alice from Bob in roomGetUsers
        let res = lobby.call(&alice, &req("presenceSet", vec![json!("hidden")])).await;
        assert_eq!(res, Outcome::Result(json!({"status": "hidden"})));
        let Outcome::Result(rooms) = lobby.call(&bob, &req("roomGetUsers", vec![json!(MAIN_ROOM_ID)])).await else {
            panic!("expected rooms");
        };
        let names: Vec<&str> = rooms[0]["usersView"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|u| u["userName"].as_str())
            .collect();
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
                .call(&alice, &req("roomJoinTable", vec![json!("s1"), json!(MAIN_ROOM_ID), json!(tid), json!("Alice"), json!("Human"), json!(6), json!({})]))
                .await,
            Outcome::Result(json!(true))
        );
        assert_eq!(
            lobby
                .call(&bob, &req("roomJoinTable", vec![json!("s2"), json!(MAIN_ROOM_ID), json!(tid), json!("Bob"), json!("Human"), json!(6), json!({})]))
                .await,
            Outcome::Result(json!(true))
        );

        // Chat with ignore
        let Outcome::Result(Value::String(chat_id)) = lobby.call(&alice, &req("chatFindByTable", vec![json!(tid)])).await else {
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
}
