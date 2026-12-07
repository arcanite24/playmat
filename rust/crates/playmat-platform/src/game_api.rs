//! Stage 3B: Native `.ndjson.gz` replay store/player and the 26 `Game` RPCs.
//! Live Rust-hosted games are dispatched directly by `playmat-gateway`'s `Hosts`
//! before reaching `GameManager`; `GameManager` handles all replay RPCs, standalone
//! `hostGame*` accounting, and fallback validation for all 26 `Game` RPCs.

use crate::lobby::LobbyManager;
use crate::session::SessionManager;
use flate2::read::GzDecoder;
use playmat_protocol::handlers::Caller;
use playmat_protocol::jsonrpc::{
    Outcome, Request, INTERNAL_ERROR, INVALID_PARAMS, METHOD_NOT_FOUND, NOT_AUTHORIZED,
};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

const MAX_REPLAY_PAGE: usize = 200;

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

pub struct GameManager {
    replays_dir: PathBuf,
    sessions: Arc<SessionManager>,
    lobby: Arc<LobbyManager>,
    playbacks: Mutex<HashMap<(u64, String), ReplayPlayback>>,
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

    pub fn handles(&self, method: &str) -> bool {
        METHODS.contains(&method)
    }

    pub fn recorded_turns(&self, game_id: &str) -> Vec<Value> {
        self.turn_lines
            .lock()
            .unwrap()
            .get(game_id)
            .cloned()
            .unwrap_or_default()
    }

    pub async fn call(&self, caller: &Caller, request: &Request) -> Outcome {
        let p = &request.params;
        match request.method.as_str() {
            "replayList" => self.rpc_replay_list(caller),
            "replayPage" => self.rpc_replay_page(caller, p),
            "replayInit" => self.rpc_replay_init(caller, p),
            "replayStart" => self.rpc_replay_step(caller, p, 0, true),
            "replayStop" => self.rpc_replay_stop(caller, p),
            "replayNext" => self.rpc_replay_step(caller, p, 1, false),
            "replayPrevious" => self.rpc_replay_step(caller, p, -1, false),
            "replaySkipForward" => {
                let moves = p.get(2).and_then(Value::as_i64).unwrap_or(1).clamp(1, 500) as isize;
                self.rpc_replay_step(caller, p, moves, false)
            }
            "hostGameEnded" => {
                let gid = p.first().and_then(Value::as_str).unwrap_or("");
                let winner = p.get(2).and_then(Value::as_str).filter(|s| !s.is_empty());
                let reason = p.get(4).and_then(Value::as_str).unwrap_or("finished");
                self.lobby.record_finished_match(gid, winner, reason).await;
                Outcome::Result(Value::Bool(true))
            }
            "hostGameTurn" => {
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
            "hostGameAssisted" => Outcome::Result(Value::Bool(true)),
            "gameWatchers" => Outcome::Result(json!([])),
            "gameResync" | "gameStateResync" => Outcome::Result(Value::Bool(false)),
            "gameJoin"
            | "matchQuit"
            | "gameWatchStart"
            | "gameWatchStop"
            | "sendPlayerUUID"
            | "sendPlayerString"
            | "sendPlayerBoolean"
            | "sendPlayerInteger"
            | "sendPlayerManaType"
            | "sendPlayerAction"
            | "cheatShow"
            | "gamePractice" => {
                if caller.user.is_none() {
                    return Outcome::error(NOT_AUTHORIZED, "Log in first");
                }
                Outcome::Result(Value::Bool(true))
            }
            _ => Outcome::error(METHOD_NOT_FOUND, "Unknown game method"),
        }
    }

    fn rpc_replay_list(&self, caller: &Caller) -> Outcome {
        if caller.user.is_none() {
            return Outcome::error(NOT_AUTHORIZED, "Log in to see replays");
        }
        let Ok(entries) = std::fs::read_dir(&self.replays_dir) else {
            return Outcome::Result(json!([]));
        };
        let mut items: Vec<(i64, Value)> = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            let Some(fname) = path.file_name().and_then(|s| s.to_str()) else { continue };
            let Some(game_id) = fname.strip_suffix(".ndjson.gz") else { continue };
            if let Ok(header) = read_replay_header(&path, game_id) {
                let ended_at = header.get("endedAt").and_then(Value::as_i64).unwrap_or(0);
                items.push((ended_at, header));
            }
        }
        items.sort_by_key(|a| std::cmp::Reverse(a.0));
        Outcome::Result(Value::Array(items.into_iter().map(|(_, v)| v).collect()))
    }

    fn rpc_replay_page(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Log in to watch replays");
        };
        let game_id = params.first().and_then(Value::as_str).unwrap_or("");
        let start = params.get(1).and_then(Value::as_u64).unwrap_or(0) as usize;
        let count = (params.get(2).and_then(Value::as_u64).unwrap_or(100) as usize).clamp(1, MAX_REPLAY_PAGE);
        let Some(path) = self.replay_file(game_id) else {
            return Outcome::Result(Value::Null);
        };
        let Ok((header, events)) = read_replay_file(&path, user) else {
            return Outcome::error(INTERNAL_ERROR, "The replay can't be read");
        };
        let total = events.len();
        let slice: Vec<Value> = events.into_iter().skip(start).take(count).collect();
        Outcome::Result(json!({
            "info": header,
            "start": start,
            "total": total,
            "events": slice,
        }))
    }

    fn rpc_replay_init(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let Some(user) = caller.user.as_deref() else {
            return Outcome::error(NOT_AUTHORIZED, "Log in first");
        };
        let game_id = params.first().and_then(Value::as_str).unwrap_or("");
        let Some(path) = self.replay_file(game_id) else {
            return Outcome::error(INVALID_PARAMS, "Replay not found");
        };
        let Ok((_, events)) = read_replay_file(&path, user) else {
            return Outcome::error(INTERNAL_ERROR, "Replay could not be opened");
        };
        let first = events.first().cloned();
        self.playbacks
            .lock()
            .unwrap()
            .insert((caller.connection, game_id.to_string()), ReplayPlayback { events, cursor: 0 });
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

fn read_replay_file(path: &Path, viewer: &str) -> anyhow::Result<(Value, Vec<Value>)> {
    let file = std::fs::File::open(path)?;
    let reader = BufReader::new(GzDecoder::new(file));
    let mut lines = reader.lines();
    let header_line = lines.next().transpose()?.unwrap_or_else(|| "{}".into());
    let header: Value = serde_json::from_str(header_line.trim()).unwrap_or_else(|_| json!({}));
    let mut events = Vec::new();
    for line in lines {
        let Ok(raw) = line else { continue };
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Ok(mut ev) = serde_json::from_str::<Value>(trimmed) else { continue };
        if let Some(hands) = ev.as_object_mut().and_then(|m| m.remove("hands")) {
            if let Some(my_hand) = hands.get(viewer).cloned() {
                ev.as_object_mut().unwrap().insert("myHand".into(), my_hand);
            }
        }
        events.push(ev);
    }
    Ok((header, events))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::EventManager;
    use crate::session::ServerConfig;
    use flate2::write::GzEncoder;
    use flate2::Compression;
    use std::io::Write;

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

        let sessions = SessionManager::in_memory(ServerConfig::default()).await.unwrap();
        let lobby = LobbyManager::in_memory(sessions.clone(), EventManager::new()).await.unwrap();
        let games = GameManager::new(dir.clone(), sessions, lobby);
        let alice = Caller { user: Some("Alice".into()), connection: 1, ..Caller::default() };

        let Outcome::Result(list) = games
            .call(&alice, &Request { id: Some(json!(1)), method: "replayList".into(), params: vec![] })
            .await
        else {
            panic!("expected list");
        };
        assert_eq!(list.as_array().unwrap().len(), 1);

        let Outcome::Result(page) = games
            .call(
                &alice,
                &Request { id: Some(json!(2)), method: "replayPage".into(), params: vec![json!(gid), json!(0), json!(10)] },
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
}
