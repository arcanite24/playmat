//! Stage 3B: Native `.ndjson.gz` replay store/player and the 26 `Game` RPCs.
//! Live Rust-hosted games are dispatched directly by `playmat-gateway`'s `Hosts`
//! before reaching `GameManager`; `GameManager` handles all replay RPCs, standalone
//! `hostGame*` accounting, and fallback validation for all 26 `Game` RPCs.

use crate::lobby::LobbyManager;
use crate::session::SessionManager;
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use flate2::Compression;
use playmat_protocol::handlers::Caller;
use playmat_protocol::jsonrpc::{Outcome, Request, INTERNAL_ERROR, INVALID_PARAMS, METHOD_NOT_FOUND, NOT_AUTHORIZED};
use serde_json::{json, Value};
use std::collections::{HashMap, VecDeque};
use std::io::{BufRead, BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::UNIX_EPOCH;

const MAX_REPLAY_PAGE: usize = 200;
const MAX_LOG_PAGE: usize = 5_000;
const MAX_CACHED_REPLAYS: usize = 4;
const MAX_CACHE_BYTES: usize = 64 * 1024 * 1024;

/// All 26 `Game` RPCs.
pub const METHODS: &[&str] = &[
    "gameJoin",
    "hostGameEnded",
    "hostGameTurn",
    "hostGameAssisted",
    "gameResync",
    "gameStateResync",
    "matchQuit",
    "gameWatchStart",
    "replayList",
    "replayPage",
    "gameWatchers",
    "gameWatchStop",
    "sendPlayerUUID",
    "sendPlayerString",
    "sendPlayerBoolean",
    "sendPlayerInteger",
    "sendPlayerManaType",
    "sendPlayerAction",
    "cheatShow",
    "gamePractice",
    "replayInit",
    "replayStart",
    "replayStop",
    "replayNext",
    "replayPrevious",
    "replaySkipForward",
];

struct ReplayPlayback {
    events: Vec<Value>,
    cursor: usize,
}

struct CachedReplay {
    file_stamp: (u128, u64),
    header: Value,
    raw_lines: Vec<String>,
    log_indices: Vec<usize>,
    byte_size: usize,
}

pub struct GameManager {
    replays_dir: PathBuf,
    sessions: Arc<SessionManager>,
    lobby: Arc<LobbyManager>,
    playbacks: Mutex<HashMap<(u64, String), ReplayPlayback>>,
    /// Bounded LRU cache of decompressed replay NDJSON lines so paginated `replayPage` calls
    /// do not re-decompress and re-parse the entire file on every page.
    replay_cache: Mutex<VecDeque<(String, Arc<CachedReplay>)>>,
    /// Solo turn snapshots recorded by `hostGameTurn` in standalone mode.
    turn_lines: Mutex<HashMap<String, Vec<Value>>>,
}

impl GameManager {
    pub fn new(replays_dir: PathBuf, sessions: Arc<SessionManager>, lobby: Arc<LobbyManager>) -> Arc<Self> {
        Arc::new(Self {
            replays_dir,
            sessions,
            lobby,
            playbacks: Mutex::new(HashMap::new()),
            replay_cache: Mutex::new(VecDeque::new()),
            turn_lines: Mutex::new(HashMap::new()),
        })
    }

    pub fn from_env(sessions: Arc<SessionManager>, lobby: Arc<LobbyManager>) -> Arc<Self> {
        let dir = std::env::var("XMAGE_REPLAYS_DIR")
            .ok()
            .filter(|v| !v.trim().is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("replays"));
        Self::new(dir, sessions, lobby)
    }

    pub fn replays_dir(&self) -> &Path {
        &self.replays_dir
    }

    pub fn handles(&self, method: &str) -> bool {
        METHODS.contains(&method)
    }

    pub fn recorded_turns(&self, game_id: &str) -> Vec<Value> {
        self.turn_lines.lock().unwrap().get(game_id).cloned().unwrap_or_default()
    }

    pub(crate) fn forget_turns(&self, game_id: &str) {
        self.turn_lines.lock().unwrap().remove(game_id);
    }

    /// Evicts any active replay playback buffers held by `connection`.
    pub fn evict_connection(&self, connection: u64) {
        self.playbacks.lock().unwrap().retain(|(conn, _), _| *conn != connection);
    }

    /// Puts the turns before the one a carried-on game starts from ahead of those its host sends.
    pub(crate) fn carry_turns(&self, game_id: &str, earlier: Vec<Value>) {
        self.turn_lines.lock().unwrap().entry(game_id.to_string()).or_default().splice(0..0, earlier);
    }

    pub async fn call(&self, caller: &Caller, request: &Request) -> Outcome {
        let p = &request.params;
        match request.method.as_str() {
            "replayList" => self.rpc_replay_list(caller).await,
            "replayPage" => self.rpc_replay_page(caller, p).await,
            "replayInit" => self.rpc_replay_init(caller, p).await,
            "replayStart" => self.rpc_replay_step(caller, p, 0, true),
            "replayStop" => self.rpc_replay_stop(caller, p),
            "replayNext" => self.rpc_replay_step(caller, p, 1, false),
            "replayPrevious" => self.rpc_replay_step(caller, p, -1, false),
            "replaySkipForward" => {
                let moves = p.get(2).and_then(Value::as_i64).unwrap_or(1).clamp(1, 500) as isize;
                self.rpc_replay_step(caller, p, moves, false)
            }
            "hostGameEnded" => {
                if !is_internal_host_caller(caller) {
                    return Outcome::error(METHOD_NOT_FOUND, "Method not found");
                }
                let gid = p.first().and_then(Value::as_str).unwrap_or("");
                let winner = p.get(2).and_then(Value::as_str).filter(|s| !s.is_empty());
                let reason = p.get(4).and_then(Value::as_str).unwrap_or("finished");
                self.lobby.record_finished_match(gid, winner, reason).await;
                Outcome::Result(Value::Bool(true))
            }
            "hostGameTurn" => {
                if !is_internal_host_caller(caller) {
                    return Outcome::error(METHOD_NOT_FOUND, "Method not found");
                }
                let gid = p.first().and_then(Value::as_str).unwrap_or("").to_string();
                let turn = p.get(2).and_then(Value::as_i64).unwrap_or(0);
                let active = p.get(3).and_then(Value::as_str).unwrap_or("").to_string();
                let line = p.get(4).cloned().unwrap_or(Value::Null);
                if !gid.is_empty() {
                    self.turn_lines.lock().unwrap().entry(gid).or_default().push(json!({
                        "turn": turn,
                        "activePlayerId": active,
                        "line": line,
                    }));
                }
                Outcome::Result(Value::Bool(true))
            }
            "hostGameAssisted" => {
                if !is_internal_host_caller(caller) {
                    return Outcome::error(METHOD_NOT_FOUND, "Method not found");
                }
                Outcome::Result(Value::Bool(true))
            }
            "gameWatchers" => {
                if caller.user.is_none() {
                    return Outcome::error(NOT_AUTHORIZED, "Log in first");
                }
                let gid = p.first().and_then(Value::as_str).unwrap_or("");
                Outcome::Result(json!(self.lobby.watchers_for_game(gid)))
            }
            "gameResync" | "gameStateResync" => Outcome::Result(Value::Bool(false)),
            "gameJoin" | "matchQuit" | "gameWatchStart" | "gameWatchStop" | "sendPlayerUUID" | "sendPlayerString"
            | "sendPlayerBoolean" | "sendPlayerInteger" | "sendPlayerManaType" | "sendPlayerAction" | "cheatShow"
            | "gamePractice" => {
                if caller.user.is_none() {
                    return Outcome::error(NOT_AUTHORIZED, "Log in first");
                }
                Outcome::Result(Value::Bool(true))
            }
            _ => Outcome::error(METHOD_NOT_FOUND, "Unknown game method"),
        }
    }

    async fn rpc_replay_list(&self, caller: &Caller) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Log in to see replays");
        };
        let is_staff = self.sessions.staff_role_of(caller).await.is_some();
        let dir = self.replays_dir.clone();
        let user_owned = user.to_string();
        let items = tokio::task::spawn_blocking(move || {
            let Ok(entries) = std::fs::read_dir(&dir) else {
                return Vec::new();
            };
            let mut items: Vec<(i64, Value)> = Vec::new();
            for entry in entries.flatten() {
                let path = entry.path();
                let Some(fname) = path.file_name().and_then(|s| s.to_str()) else { continue };
                let Some(game_id) = fname.strip_suffix(".ndjson.gz") else { continue };
                if let Ok(header) = read_replay_header(&path, game_id) {
                    if !can_view_replay(&header, &user_owned, is_staff) {
                        continue;
                    }
                    let ended_at = header.get("endedAt").and_then(Value::as_i64).unwrap_or(0);
                    items.push((ended_at, header));
                }
            }
            items.sort_by_key(|a| std::cmp::Reverse(a.0));
            items.into_iter().map(|(_, v)| v).collect::<Vec<Value>>()
        })
        .await
        .unwrap_or_default();
        Outcome::Result(Value::Array(items))
    }

    async fn rpc_replay_page(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Log in to watch replays");
        };
        let game_id = params.first().and_then(Value::as_str).unwrap_or("");
        let start = params.get(1).and_then(Value::as_u64).unwrap_or(0) as usize;
        let logs_only = params.get(3).and_then(Value::as_bool).unwrap_or(false);
        let max_page = if logs_only { MAX_LOG_PAGE } else { MAX_REPLAY_PAGE };
        let default_page = if logs_only { MAX_LOG_PAGE } else { 100 };
        let count = (params.get(2).and_then(Value::as_u64).unwrap_or(default_page as u64) as usize).clamp(1, max_page);
        let Some(path) = self.replay_file(game_id) else {
            return Outcome::Result(Value::Null);
        };
        let is_staff = self.sessions.staff_role_of(caller).await.is_some();
        let reveal_hand = self.sessions.accounts_enabled();
        let cached = match self.load_cached_replay(game_id, &path).await {
            Ok(c) => c,
            Err(_) => return Outcome::error(INTERNAL_ERROR, "The replay can't be read"),
        };
        if !can_view_replay(&cached.header, user, is_staff) {
            return Outcome::error(NOT_AUTHORIZED, "This replay is private");
        }
        let user_owned = user.to_string();
        let cached_for_slice = Arc::clone(&cached);
        let parsed = tokio::task::spawn_blocking(move || {
            slice_cached_replay(&cached_for_slice, start, count, logs_only, &user_owned, reveal_hand)
        })
        .await;
        let Ok((total, slice)) = parsed else {
            return Outcome::error(INTERNAL_ERROR, "The replay can't be read");
        };
        Outcome::Result(json!({
            "info": cached.header,
            "start": start,
            "total": total,
            "events": slice,
        }))
    }

    async fn load_cached_replay(&self, game_id: &str, path: &Path) -> anyhow::Result<Arc<CachedReplay>> {
        let meta = std::fs::metadata(path)?;
        let mtime = meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos());
        let stamp = (mtime, meta.len());
        {
            let mut cache = self.replay_cache.lock().unwrap();
            if let Some(pos) = cache.iter().position(|(k, v)| k == game_id && v.file_stamp == stamp) {
                let entry = cache.remove(pos).unwrap();
                let arc = Arc::clone(&entry.1);
                cache.push_back(entry);
                return Ok(arc);
            }
        }
        let path_owned = path.to_path_buf();
        let loaded = tokio::task::spawn_blocking(move || read_replay_lines(&path_owned, stamp)).await??;
        let arc = Arc::new(loaded);
        if arc.byte_size <= MAX_CACHE_BYTES {
            let mut cache = self.replay_cache.lock().unwrap();
            cache.retain(|(k, _)| k != game_id);
            let mut total_bytes: usize = cache.iter().map(|(_, v)| v.byte_size).sum();
            while !cache.is_empty()
                && (cache.len() >= MAX_CACHED_REPLAYS || total_bytes + arc.byte_size > MAX_CACHE_BYTES)
            {
                if let Some((_, evicted)) = cache.pop_front() {
                    total_bytes = total_bytes.saturating_sub(evicted.byte_size);
                }
            }
            cache.push_back((game_id.to_string(), Arc::clone(&arc)));
        }
        Ok(arc)
    }

    async fn rpc_replay_init(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Log in first");
        };
        let game_id = params.first().and_then(Value::as_str).unwrap_or("");
        let Some(path) = self.replay_file(game_id) else {
            return Outcome::error(INVALID_PARAMS, "Replay not found");
        };
        let is_staff = self.sessions.staff_role_of(caller).await.is_some();
        let reveal_hand = self.sessions.accounts_enabled();
        let user_owned = user.to_string();
        let read = tokio::task::spawn_blocking(move || read_replay_file(&path, &user_owned, reveal_hand)).await;
        let Ok(Ok((header, events))) = read else {
            return Outcome::error(INTERNAL_ERROR, "Replay could not be opened");
        };
        if !can_view_replay(&header, user, is_staff) {
            return Outcome::error(NOT_AUTHORIZED, "This replay is private");
        }
        let first = events.first().cloned();
        {
            let mut pb = self.playbacks.lock().unwrap();
            pb.retain(|(conn, _), _| *conn != caller.connection);
            pb.insert((caller.connection, game_id.to_string()), ReplayPlayback { events, cursor: 0 });
        }
        if let Some(ev) = first {
            self.sessions.push_to_connection(
                caller.connection,
                json!({"method": "REPLAY_INIT", "objectId": game_id, "data": ev}),
            );
        }
        Outcome::Result(Value::Bool(true))
    }

    fn rpc_replay_step(&self, caller: &Caller, params: &[Value], delta: isize, reset: bool) -> Outcome {
        let game_id = params.first().and_then(Value::as_str).unwrap_or("");
        let event = {
            let mut pb = self.playbacks.lock().unwrap();
            let Some(state) = pb.get_mut(&(caller.connection, game_id.to_string())) else {
                return Outcome::Result(Value::Bool(false));
            };
            if state.events.is_empty() {
                return Outcome::Result(Value::Bool(false));
            }
            if reset {
                state.cursor = 0;
            } else {
                let next = (state.cursor as isize + delta).clamp(0, (state.events.len() - 1) as isize) as usize;
                state.cursor = next;
            }
            state.events.get(state.cursor).cloned()
        };
        if let Some(ev) = event {
            self.sessions.push_to_connection(
                caller.connection,
                json!({"method": "REPLAY_UPDATE", "objectId": game_id, "data": ev}),
            );
        }
        Outcome::Result(Value::Bool(true))
    }

    fn rpc_replay_stop(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let game_id = params.first().and_then(Value::as_str).unwrap_or("");
        self.playbacks.lock().unwrap().remove(&(caller.connection, game_id.to_string()));
        self.sessions.push_to_connection(
            caller.connection,
            json!({"method": "REPLAY_DONE", "objectId": game_id, "data": Value::Null}),
        );
        Outcome::Result(Value::Bool(true))
    }

    fn replay_file(&self, game_id: &str) -> Option<PathBuf> {
        if game_id.is_empty() || game_id.contains(['/', '\\', '.']) {
            return None;
        }
        let path = self.replays_dir.join(format!("{game_id}.ndjson.gz"));
        path.is_file().then_some(path)
    }
}

const MAX_REPLAY_EVENTS: usize = 20_000;

fn is_internal_host_caller(caller: &Caller) -> bool {
    caller.connection == 0 && caller.user.is_none() && caller.ip.is_empty()
}

#[derive(Debug, Clone)]
pub struct HostedReplayPlayer {
    pub name: String,
    pub human: bool,
}

#[derive(Debug, Clone)]
pub struct HostedReplayMetadata {
    pub table_id: Option<String>,
    pub table_name: Option<String>,
    pub game_type: Option<String>,
    pub deck_type: Option<String>,
    pub players: Vec<HostedReplayPlayer>,
    pub started_at: i64,
    pub ended_at: i64,
    pub result: String,
    pub turns: u32,
    pub private: bool,
    pub spectators_allowed: bool,
}

/// Finalizes `<game_id>.ndjson.gz.part` into `<game_id>.ndjson.gz` with a `ReplayInfo` header line
/// matching `read_replay_header` and `read_replay_file`.
pub fn finalize_hosted_replay(replays_dir: &Path, game_id: &str, meta: &HostedReplayMetadata) -> anyhow::Result<bool> {
    if game_id.is_empty() || game_id.contains(['/', '\\', '.']) {
        anyhow::bail!("invalid game id for replay");
    }
    let part_path = replays_dir.join(format!("{game_id}.ndjson.gz.part"));
    if !part_path.is_file() {
        return Ok(false);
    }
    let event_lines: Vec<String> = {
        let file = std::fs::File::open(&part_path)?;
        let reader = BufReader::new(GzDecoder::new(file));
        let mut lines = Vec::new();
        for line in reader.lines() {
            let line = line?;
            let trimmed = line.trim();
            if !trimmed.is_empty() {
                lines.push(trimmed.to_string());
            }
        }
        lines
    };
    if event_lines.is_empty() {
        let _ = std::fs::remove_file(&part_path);
        return Ok(false);
    }

    let mut header = serde_json::Map::new();
    header.insert("version".into(), json!(1));
    header.insert("gameId".into(), json!(game_id));
    if let Some(tid) = meta.table_id.as_deref().filter(|s| !s.is_empty()) {
        header.insert("tableId".into(), json!(tid));
    }
    if let Some(tname) = meta.table_name.as_deref().filter(|s| !s.is_empty()) {
        header.insert("tableName".into(), json!(tname));
    }
    if let Some(gtype) = meta.game_type.as_deref().filter(|s| !s.is_empty()) {
        header.insert("gameType".into(), json!(gtype));
    }
    if let Some(dtype) = meta.deck_type.as_deref().filter(|s| !s.is_empty()) {
        header.insert("deckType".into(), json!(dtype));
    }
    header.insert(
        "players".into(),
        Value::Array(meta.players.iter().map(|p| json!({"name": p.name, "human": p.human})).collect()),
    );
    header.insert("startedAt".into(), json!(meta.started_at));
    header.insert("endedAt".into(), json!(meta.ended_at));
    header.insert("result".into(), json!(meta.result));
    header.insert("turns".into(), json!(meta.turns));
    header.insert("events".into(), json!(event_lines.len()));
    header.insert("truncated".into(), json!(event_lines.len() >= MAX_REPLAY_EVENTS));
    if meta.private {
        header.insert("private".into(), json!(true));
    }
    if !meta.spectators_allowed {
        header.insert("spectatorsAllowed".into(), json!(false));
    }

    let tmp_path = replays_dir.join(format!("{game_id}.ndjson.gz.tmp"));
    let final_path = replays_dir.join(format!("{game_id}.ndjson.gz"));
    let write_res = (|| -> anyhow::Result<()> {
        let file = std::fs::File::create(&tmp_path)?;
        let mut gz = GzEncoder::new(BufWriter::new(file), Compression::default());
        writeln!(gz, "{}", Value::Object(header))?;
        for line in &event_lines {
            writeln!(gz, "{line}")?;
        }
        let mut buf = gz.finish()?;
        buf.flush()?;
        Ok(())
    })();
    if let Err(err) = write_res {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(err);
    }
    if let Err(err) = std::fs::rename(&tmp_path, &final_path) {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(err.into());
    }
    let _ = std::fs::remove_file(&part_path);
    Ok(true)
}

fn read_replay_header(path: &Path, game_id: &str) -> anyhow::Result<Value> {
    let file = std::fs::File::open(path)?;
    let mut reader = BufReader::new(GzDecoder::new(file));
    let mut line = String::new();
    reader.read_line(&mut line)?;
    let mut v: Value = serde_json::from_str(line.trim()).unwrap_or_else(|_| json!({}));
    if let Some(obj) = v.as_object_mut() {
        obj.entry("gameId".to_string()).or_insert_with(|| json!(game_id));
    }
    Ok(v)
}

fn is_replay_private(header: &Value) -> bool {
    header.get("private").and_then(Value::as_bool) == Some(true)
        || header.get("spectatorsAllowed").and_then(Value::as_bool) == Some(false)
}

fn is_replay_participant(header: &Value, user: &str) -> bool {
    header.get("players").and_then(Value::as_array).is_some_and(|players| {
        players.iter().any(|p| {
            p.as_str()
                .or_else(|| p.get("name").and_then(Value::as_str))
                .is_some_and(|name| name.eq_ignore_ascii_case(user))
        })
    })
}

fn can_view_replay(header: &Value, user: &str, is_staff: bool) -> bool {
    !is_replay_private(header) || is_staff || is_replay_participant(header, user)
}

fn parse_replay_event(raw: &str, viewer: &str, reveal_hand: bool) -> Option<Value> {
    let mut ev = serde_json::from_str::<Value>(raw).ok()?;
    if let Some(hands) = ev.as_object_mut().and_then(|m| m.remove("hands")) {
        if reveal_hand {
            if let Some(my_hand) = hands
                .as_object()
                .and_then(|m| m.iter().find(|(k, _)| k.eq_ignore_ascii_case(viewer)).map(|(_, v)| v.clone()))
            {
                ev.as_object_mut().unwrap().insert("myHand".into(), my_hand);
            }
        }
    }
    Some(ev)
}

fn read_replay_lines(path: &Path, file_stamp: (u128, u64)) -> anyhow::Result<CachedReplay> {
    let file = std::fs::File::open(path)?;
    let reader = BufReader::new(GzDecoder::new(file));
    let mut lines = reader.lines();
    let header_line = lines.next().transpose()?.unwrap_or_else(|| "{}".into());
    let header: Value = serde_json::from_str(header_line.trim()).unwrap_or_else(|_| json!({}));
    let mut raw_lines = Vec::new();
    let mut log_indices = Vec::new();
    let mut byte_size = header_line.len();
    for line in lines {
        let Ok(raw) = line else { continue };
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        let owned = if trimmed.len() == raw.len() { raw } else { trimmed.to_string() };
        byte_size += owned.len();
        let idx = raw_lines.len();
        // Fast prefilter for `{"t": ..., "log": ...}` entries (verified on parse in `slice_cached_replay`).
        if owned.contains("\"log\":") {
            log_indices.push(idx);
        }
        raw_lines.push(owned);
    }
    Ok(CachedReplay { file_stamp, header, raw_lines, log_indices, byte_size })
}

fn slice_cached_replay(
    cached: &CachedReplay,
    start: usize,
    count: usize,
    logs_only: bool,
    viewer: &str,
    reveal_hand: bool,
) -> (usize, Vec<Value>) {
    if logs_only {
        let total = cached.log_indices.len();
        let slice = cached
            .log_indices
            .iter()
            .skip(start)
            .take(count)
            .filter_map(|&idx| {
                let ev = parse_replay_event(&cached.raw_lines[idx], viewer, reveal_hand)?;
                ev.get("log").is_some().then_some(ev)
            })
            .collect();
        (total, slice)
    } else {
        let total = cached.raw_lines.len();
        let slice = cached
            .raw_lines
            .iter()
            .skip(start)
            .take(count)
            .filter_map(|raw| parse_replay_event(raw, viewer, reveal_hand))
            .collect();
        (total, slice)
    }
}

fn read_replay_file(path: &Path, viewer: &str, reveal_hand: bool) -> anyhow::Result<(Value, Vec<Value>)> {
    let cached = read_replay_lines(path, (0, 0))?;
    let events = cached.raw_lines.iter().filter_map(|raw| parse_replay_event(raw, viewer, reveal_hand)).collect();
    Ok((cached.header, events))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::EventManager;
    use crate::session::ServerConfig;

    #[tokio::test]
    async fn reads_ndjson_gz_replays_and_filters_my_hand() {
        let dir = std::env::temp_dir().join(format!("playmat-replays-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let gid = "11111111-1111-4111-8111-111111111111";
        let path = dir.join(format!("{gid}.ndjson.gz"));
        {
            let f = std::fs::File::create(&path).unwrap();
            let mut gz = GzEncoder::new(f, Compression::default());
            writeln!(gz, r#"{{"gameId":"{gid}","players":["Alice","Bob"],"endedAt":1000}}"#).unwrap();
            writeln!(gz, r#"{{"t":1,"view":{{"turn":1}},"hands":{{"Alice":["Bolt"],"Bob":["Island"]}}}}"#).unwrap();
            writeln!(gz, r#"{{"t":2,"log":"Alice casts Bolt"}}"#).unwrap();
            gz.finish().unwrap();
        }

        let sessions =
            SessionManager::in_memory(ServerConfig { accounts: true, ..ServerConfig::default() }).await.unwrap();
        let lobby = LobbyManager::in_memory(sessions.clone(), EventManager::new()).await.unwrap();
        let games = GameManager::new(dir.clone(), sessions, lobby);
        let alice = Caller { user: Some("Alice".into()), connection: 1, ..Caller::default() };

        let Outcome::Result(list) =
            games.call(&alice, &Request { id: Some(json!(1)), method: "replayList".into(), params: vec![] }).await
        else {
            panic!("expected list");
        };
        assert_eq!(list.as_array().unwrap().len(), 1);

        let Outcome::Result(page) = games
            .call(
                &alice,
                &Request {
                    id: Some(json!(2)),
                    method: "replayPage".into(),
                    params: vec![json!(gid), json!(0), json!(10)],
                },
            )
            .await
        else {
            panic!("expected page");
        };
        assert_eq!(page["total"].as_u64(), Some(2));
        assert_eq!(page["events"][0]["myHand"], json!(["Bolt"]));
        assert!(page["events"][0].get("hands").is_none());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn finalize_hosted_replay_is_listed_and_served_by_game_manager() {
        let dir = std::env::temp_dir().join(format!("playmat-finalize-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let gid = "22222222-2222-4222-8222-222222222222";
        let part_path = dir.join(format!("{gid}.ndjson.gz.part"));
        {
            let f = std::fs::File::create(&part_path).unwrap();
            let mut gz = GzEncoder::new(f, Compression::default());
            writeln!(gz, r#"{{"t":10,"view":{{"turn":1}},"hands":{{"Alice":["Sol Ring"]}}}}"#).unwrap();
            writeln!(gz, r#"{{"t":25,"log":{{"message":"Alice casts Sol Ring"}}}}"#).unwrap();
            gz.finish().unwrap();
        }

        let meta = HostedReplayMetadata {
            table_id: Some("tbl-1".into()),
            table_name: Some("Standalone Duel".into()),
            game_type: Some("Two Player Duel".into()),
            deck_type: Some("Constructed - Modern".into()),
            players: vec![
                HostedReplayPlayer { name: "Alice".into(), human: true },
                HostedReplayPlayer { name: "Bot".into(), human: false },
            ],
            started_at: 1000,
            ended_at: 2000,
            result: "Player Alice is the winner".into(),
            turns: 4,
            private: false,
            spectators_allowed: true,
        };
        assert!(finalize_hosted_replay(&dir, gid, &meta).unwrap());
        assert!(!part_path.exists());
        assert!(dir.join(format!("{gid}.ndjson.gz")).is_file());

        let sessions =
            SessionManager::in_memory(ServerConfig { accounts: true, ..ServerConfig::default() }).await.unwrap();
        let lobby = LobbyManager::in_memory(sessions.clone(), EventManager::new()).await.unwrap();
        let games = GameManager::new(dir.clone(), sessions, lobby);
        let alice = Caller { user: Some("Alice".into()), connection: 1, ..Caller::default() };

        let Outcome::Result(list) =
            games.call(&alice, &Request { id: Some(json!(1)), method: "replayList".into(), params: vec![] }).await
        else {
            panic!("expected replayList");
        };
        assert_eq!(list.as_array().unwrap().len(), 1);
        assert_eq!(list[0]["gameId"], gid);
        assert_eq!(list[0]["tableName"], "Standalone Duel");
        assert_eq!(list[0]["result"], "Player Alice is the winner");
        assert_eq!(list[0]["events"], 2);
        assert_eq!(list[0]["turns"], 4);

        let Outcome::Result(page) = games
            .call(
                &alice,
                &Request {
                    id: Some(json!(2)),
                    method: "replayPage".into(),
                    params: vec![json!(gid), json!(0), json!(10)],
                },
            )
            .await
        else {
            panic!("expected replayPage");
        };
        assert_eq!(page["total"], 2);
        assert_eq!(page["info"]["gameId"], gid);
        assert_eq!(page["events"][0]["myHand"], json!(["Sol Ring"]));
        assert!(page["events"][0].get("hands").is_none());
        assert_eq!(page["events"][1]["log"]["message"], "Alice casts Sol Ring");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn security_replay_privacy_my_hand_and_playback_cap() {
        let dir = std::env::temp_dir().join(format!("playmat-replay-sec-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();

        let pub_gid = "33333333-3333-4333-8333-333333333333";
        let priv_gid = "44444444-4444-4444-8444-444444444444";
        let nospec_gid = "55555555-5555-4555-8555-555555555555";
        for (gid, extra_header) in
            [(pub_gid, ""), (priv_gid, r#","private":true"#), (nospec_gid, r#","spectatorsAllowed":false"#)]
        {
            let f = std::fs::File::create(dir.join(format!("{gid}.ndjson.gz"))).unwrap();
            let mut gz = GzEncoder::new(f, Compression::default());
            writeln!(
                gz,
                r#"{{"gameId":"{gid}","players":[{{"name":"Alice","human":true}},{{"name":"Bob","human":true}}],"endedAt":1000{extra_header}}}"#
            )
            .unwrap();
            writeln!(gz, r#"{{"t":1,"view":{{"turn":1}},"hands":{{"Alice":["Bolt"],"Bob":["Island"]}}}}"#).unwrap();
            gz.finish().unwrap();
        }

        // With accounts disabled, myHand must not be revealed even to a matching name
        let no_acct_sessions = SessionManager::in_memory(ServerConfig::default()).await.unwrap();
        let no_acct_lobby = LobbyManager::in_memory(no_acct_sessions.clone(), EventManager::new()).await.unwrap();
        let no_acct_games = GameManager::new(dir.clone(), no_acct_sessions, no_acct_lobby);
        let alice_no_acct = Caller { user: Some("alice".into()), connection: 1, ..Caller::default() };
        let Outcome::Result(no_acct_page) = no_acct_games
            .call(
                &alice_no_acct,
                &Request {
                    id: Some(json!(1)),
                    method: "replayPage".into(),
                    params: vec![json!(pub_gid), json!(0), json!(10)],
                },
            )
            .await
        else {
            panic!("expected page");
        };
        assert!(no_acct_page["events"][0].get("myHand").is_none());
        assert!(no_acct_page["events"][0].get("hands").is_none());

        // With accounts enabled: case-insensitive myHand, privacy enforcement, and 1-playback cap
        let sessions =
            SessionManager::in_memory(ServerConfig { accounts: true, ..ServerConfig::default() }).await.unwrap();
        let lobby = LobbyManager::in_memory(sessions.clone(), EventManager::new()).await.unwrap();
        let games = GameManager::new(dir.clone(), sessions, lobby);
        let alice = Caller { user: Some("alice".into()), connection: 10, ..Caller::default() };
        let eve = Caller { user: Some("Eve".into()), connection: 11, ..Caller::default() };
        let staff = Caller { user: Some("Mod".into()), admin: true, connection: 12, ..Caller::default() };

        // Eve sees only public replay; Alice and staff see all 3
        let Outcome::Result(eve_list) =
            games.call(&eve, &Request { id: Some(json!(2)), method: "replayList".into(), params: vec![] }).await
        else {
            panic!("expected list");
        };
        assert_eq!(eve_list.as_array().unwrap().len(), 1);
        assert_eq!(eve_list[0]["gameId"], pub_gid);

        let Outcome::Result(alice_list) =
            games.call(&alice, &Request { id: Some(json!(3)), method: "replayList".into(), params: vec![] }).await
        else {
            panic!("expected list");
        };
        assert_eq!(alice_list.as_array().unwrap().len(), 3);

        // Eve denied private and spectatorsAllowed:false replays on page and init
        for blocked in [priv_gid, nospec_gid] {
            assert!(matches!(
                games
                    .call(
                        &eve,
                        &Request {
                            id: Some(json!(4)),
                            method: "replayPage".into(),
                            params: vec![json!(blocked), json!(0), json!(10)],
                        },
                    )
                    .await,
                Outcome::Error { code: NOT_AUTHORIZED, .. }
            ));
            assert!(matches!(
                games
                    .call(
                        &eve,
                        &Request { id: Some(json!(5)), method: "replayInit".into(), params: vec![json!(blocked)] }
                    )
                    .await,
                Outcome::Error { code: NOT_AUTHORIZED, .. }
            ));
        }

        // Staff and participant can view private replay; participant gets case-insensitive myHand
        let Outcome::Result(alice_page) = games
            .call(
                &alice,
                &Request {
                    id: Some(json!(6)),
                    method: "replayPage".into(),
                    params: vec![json!(priv_gid), json!(0), json!(10)],
                },
            )
            .await
        else {
            panic!("expected page");
        };
        assert_eq!(alice_page["events"][0]["myHand"], json!(["Bolt"]));
        assert!(matches!(
            games
                .call(
                    &staff,
                    &Request {
                        id: Some(json!(7)),
                        method: "replayPage".into(),
                        params: vec![json!(priv_gid), json!(0), json!(10)],
                    },
                )
                .await,
            Outcome::Result(_)
        ));

        // Second replayInit on same connection evicts the first playback
        assert_eq!(
            games
                .call(
                    &alice,
                    &Request { id: Some(json!(8)), method: "replayInit".into(), params: vec![json!(pub_gid)] }
                )
                .await,
            Outcome::Result(json!(true))
        );
        assert_eq!(
            games
                .call(
                    &alice,
                    &Request { id: Some(json!(9)), method: "replayInit".into(), params: vec![json!(priv_gid)] }
                )
                .await,
            Outcome::Result(json!(true))
        );
        assert_eq!(
            games
                .call(
                    &alice,
                    &Request { id: Some(json!(10)), method: "replayNext".into(), params: vec![json!(pub_gid)] }
                )
                .await,
            Outcome::Result(json!(false))
        );
        assert_eq!(
            games
                .call(
                    &alice,
                    &Request { id: Some(json!(11)), method: "replayNext".into(), params: vec![json!(priv_gid)] },
                )
                .await,
            Outcome::Result(json!(true))
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn replay_page_logs_only_filters_views_caches_and_enforces_auth() {
        let dir = std::env::temp_dir().join(format!("playmat-replay-logs-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let gid = "55555555-5555-4555-8555-555555555555";
        let path = dir.join(format!("{gid}.ndjson.gz"));
        {
            let f = std::fs::File::create(&path).unwrap();
            let mut gz = GzEncoder::new(f, Compression::default());
            writeln!(
                gz,
                r#"{{"gameId":"{gid}","players":[{{"name":"Alice","human":true}}],"private":true,"endedAt":3000}}"#
            )
            .unwrap();
            // 300 view frames interleaved with 250 log entries (> MAX_REPLAY_PAGE=200)
            for i in 0..300 {
                writeln!(gz, r#"{{"t":{},"view":{{"turn":{}}}}}"#, i * 2, i + 1).unwrap();
                if i < 250 {
                    writeln!(gz, r#"{{"t":{},"log":{{"message":"Turn {} action"}}}}"#, i * 2 + 1, i + 1).unwrap();
                }
            }
            gz.finish().unwrap();
        }

        let sessions =
            SessionManager::in_memory(ServerConfig { accounts: true, ..ServerConfig::default() }).await.unwrap();
        let lobby = LobbyManager::in_memory(sessions.clone(), EventManager::new()).await.unwrap();
        let games = GameManager::new(dir.clone(), sessions, lobby);
        let alice = Caller { user: Some("Alice".into()), connection: 1, ..Caller::default() };
        let bob = Caller { user: Some("Bob".into()), connection: 2, ..Caller::default() };

        // Private replay still rejects non-participants on logsOnly requests
        assert!(matches!(
            games
                .call(
                    &bob,
                    &Request {
                        id: Some(json!(1)),
                        method: "replayPage".into(),
                        params: vec![json!(gid), json!(0), json!(5000), json!(true)],
                    },
                )
                .await,
            Outcome::Error { code: NOT_AUTHORIZED, .. }
        ));

        // logsOnly=true returns all 250 log entries in one call and skips all 300 view snapshots
        let Outcome::Result(logs_page) = games
            .call(
                &alice,
                &Request {
                    id: Some(json!(2)),
                    method: "replayPage".into(),
                    params: vec![json!(gid), json!(0), json!(5000), json!(true)],
                },
            )
            .await
        else {
            panic!("expected logsOnly replayPage");
        };
        assert_eq!(logs_page["total"].as_u64(), Some(250));
        let evs = logs_page["events"].as_array().unwrap();
        assert_eq!(evs.len(), 250);
        assert!(evs.iter().all(|e| e.get("log").is_some() && e.get("view").is_none()));
        assert_eq!(evs[0]["log"]["message"], "Turn 1 action");
        assert_eq!(evs[249]["log"]["message"], "Turn 250 action");

        // Regular 3-arg replayPage still returns all 550 events paginated from cache
        let Outcome::Result(full_page) = games
            .call(
                &alice,
                &Request {
                    id: Some(json!(3)),
                    method: "replayPage".into(),
                    params: vec![json!(gid), json!(0), json!(10)],
                },
            )
            .await
        else {
            panic!("expected regular replayPage");
        };
        assert_eq!(full_page["total"].as_u64(), Some(550));
        assert_eq!(full_page["events"].as_array().unwrap().len(), 10);
        assert!(full_page["events"][0].get("view").is_some());
        assert!(full_page["events"][1].get("log").is_some());
        assert_eq!(games.replay_cache.lock().unwrap().len(), 1, "replay should be cached");

        let _ = std::fs::remove_dir_all(&dir);
    }
}
