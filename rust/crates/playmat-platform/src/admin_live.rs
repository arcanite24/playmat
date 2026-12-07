//! Stage 3C: Live Admin moderation, broadcast, server stats, updater, self-play worker,
//! and test-mode helpers (18 `Admin` RPCs).

use crate::lobby::LobbyManager;
use crate::session::{now_ms, SessionManager};
use playmat_protocol::handlers::Caller;
use playmat_protocol::jsonrpc::{Outcome, Request, INVALID_PARAMS, METHOD_NOT_FOUND, NOT_AUTHORIZED};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

pub const METHODS: &[&str] = &[
    "adminGetUsers",
    "adminDisconnectUser",
    "adminEndUserSession",
    "adminMuteUser",
    "adminLockUser",
    "adminActivateUser",
    "adminToggleActivateUser",
    "adminTableRemove",
    "adminTableWatch",
    "adminSendBroadcastMessage",
    "adminServerStats",
    "adminUpdateStatus",
    "adminUpdateApply",
    "adminUpdateRollback",
    "adminSelfPlayStatus",
    "adminSelfPlaySet",
    "testEndGame",
    "testConcedeMatch",
];

#[derive(Default)]
struct AdminLiveState {
    selfplay_paused: bool,
    selfplay_quiet_utc: String,
    selfplay_cpu_max: i64,
    selfplay_games_max: i64,
    selfplay_jobs: i64,
    update_job: Option<Value>,
}

pub struct AdminLiveManager {
    sessions: Arc<SessionManager>,
    lobby: Arc<LobbyManager>,
    started_at: i64,
    state: Mutex<AdminLiveState>,
}

impl AdminLiveManager {
    pub fn new(sessions: Arc<SessionManager>, lobby: Arc<LobbyManager>) -> Arc<Self> {
        Arc::new(Self {
            sessions,
            lobby,
            started_at: now_ms(),
            state: Mutex::new(AdminLiveState {
                selfplay_paused: false,
                selfplay_quiet_utc: String::new(),
                selfplay_cpu_max: 50,
                selfplay_games_max: 4,
                selfplay_jobs: 1,
                update_job: None,
            }),
        })
    }

    pub fn handles(&self, method: &str) -> bool {
        METHODS.contains(&method)
    }

    pub async fn call(&self, caller: &Caller, request: &Request) -> Outcome {
        let p = &request.params;
        match request.method.as_str() {
            "adminGetUsers" => {
                let Some((role, _)) = self.sessions.staff_role_of(caller).await else {
                    return Outcome::error(NOT_AUTHORIZED, "Staff only");
                };
                let is_admin = matches!(role, "admin" | "owner");
                let users: Vec<Value> = self
                    .sessions
                    .online_sessions()
                    .into_iter()
                    .map(|s| {
                        json!({
                            "userName": s.user_name,
                            "sessionId": s.session_id,
                            "host": if is_admin { s.ip } else { String::new() },
                            "timeConnected": s.connected_at,
                            "lastActivity": s.last_activity,
                            "userState": s.state,
                            "gameInfo": s.playing,
                        })
                    })
                    .collect();
                Outcome::Result(Value::Array(users))
            }
            "adminDisconnectUser" | "adminEndUserSession" => {
                if let Err(o) = self.sessions.require_staff(caller, 1).await {
                    return o;
                }
                let target_sid = p.get(1).and_then(Value::as_str).unwrap_or("");
                let reason = p.get(2).and_then(Value::as_str).unwrap_or("Disconnected by staff");
                let ok = self.sessions.end_session_by_id(target_sid, reason);
                Outcome::Result(Value::Bool(ok))
            }
            "adminMuteUser" => {
                if let Err(o) = self.sessions.require_staff(caller, 1).await {
                    return o;
                }
                let user = p.get(1).and_then(Value::as_str).unwrap_or("");
                let minutes = p.get(2).and_then(Value::as_i64).unwrap_or(0).max(0);
                self.sessions.set_muted(user, minutes).await;
                Outcome::Result(Value::Bool(true))
            }
            "adminLockUser" => {
                if let Err(o) = self.sessions.require_staff(caller, 2).await {
                    return o;
                }
                let user = p.get(1).and_then(Value::as_str).unwrap_or("");
                let minutes = p.get(2).and_then(Value::as_i64).unwrap_or(0).max(0);
                self.sessions.set_locked(user, minutes).await;
                Outcome::Result(Value::Bool(true))
            }
            "adminActivateUser" => {
                if let Err(o) = self.sessions.require_staff(caller, 2).await {
                    return o;
                }
                let user = p.get(1).and_then(Value::as_str).unwrap_or("");
                let active = p.get(2).and_then(Value::as_bool).unwrap_or(true);
                self.sessions.set_active(user, active).await;
                Outcome::Result(Value::Bool(true))
            }
            "adminToggleActivateUser" => {
                if let Err(o) = self.sessions.require_staff(caller, 2).await {
                    return o;
                }
                let user = p.get(1).and_then(Value::as_str).unwrap_or("");
                self.sessions.toggle_active(user).await;
                Outcome::Result(Value::Bool(true))
            }
            "adminTableRemove" => {
                if let Err(o) = self.sessions.require_staff(caller, 2).await {
                    return o;
                }
                let tid = p.get(1).and_then(Value::as_str).unwrap_or("");
                Outcome::Result(Value::Bool(self.lobby.force_remove_table(tid)))
            }
            "adminTableWatch" => {
                if let Err(o) = self.sessions.require_staff(caller, 1).await {
                    return o;
                }
                let tid = p.get(1).and_then(Value::as_str).unwrap_or("");
                let table = self
                    .lobby
                    .active_tables()
                    .into_iter()
                    .find(|t| t["tableId"].as_str() == Some(tid));
                let gid = table
                    .and_then(|t| t["games"].as_array().and_then(|g| g.first()).and_then(Value::as_str).map(str::to_string));
                Outcome::Result(gid.map(Value::String).unwrap_or(Value::Null))
            }
            "adminSendBroadcastMessage" => {
                if let Err(o) = self.sessions.require_staff(caller, 2).await {
                    return o;
                }
                let msg = p.get(1).and_then(Value::as_str).unwrap_or("").trim();
                if msg.is_empty() || msg.chars().count() > 500 {
                    return Outcome::error(INVALID_PARAMS, "A broadcast is 1 to 500 characters");
                }
                self.sessions.broadcast(json!({
                    "method": "SERVER_MESSAGE",
                    "data": msg,
                }));
                Outcome::Result(Value::Bool(true))
            }
            "adminServerStats" => {
                if let Err(o) = self.sessions.require_staff(caller, 1).await {
                    return o;
                }
                let users = self.sessions.online_sessions().len();
                let tables = self.lobby.table_count();
                Outcome::Result(json!({
                    "runtime": "rust",
                    "uptimeMs": (now_ms() - self.started_at).max(0),
                    "users": users,
                    "tables": tables,
                    "games": tables,
                    "memoryUsedBytes": 0,
                    "memoryMaxBytes": 0,
                    "cpuLoad": 0.0,
                    "largeMessages": [],
                }))
            }
            "adminUpdateStatus" => {
                if let Err(o) = self.sessions.require_staff(caller, 2).await {
                    return o;
                }
                let job = self.state.lock().unwrap().update_job.clone();
                Outcome::Result(json!({
                    "currentVersion": env!("CARGO_PKG_VERSION"),
                    "latestVersion": env!("CARGO_PKG_VERSION"),
                    "updateAvailable": false,
                    "commits": [],
                    "updater": {"enabled": false, "job": job},
                }))
            }
            "adminUpdateApply" => {
                if let Err(o) = self.sessions.require_staff(caller, 3).await {
                    return o;
                }
                let version = p.first().and_then(Value::as_str).unwrap_or("");
                let job = json!({"action": "update", "version": version, "state": "queued", "at": now_ms()});
                self.state.lock().unwrap().update_job = Some(job.clone());
                Outcome::Result(json!({
                    "currentVersion": env!("CARGO_PKG_VERSION"),
                    "updater": {"enabled": true, "job": job},
                }))
            }
            "adminUpdateRollback" => {
                if let Err(o) = self.sessions.require_staff(caller, 3).await {
                    return o;
                }
                let job = json!({"action": "rollback", "state": "queued", "at": now_ms()});
                self.state.lock().unwrap().update_job = Some(job.clone());
                Outcome::Result(json!({
                    "currentVersion": env!("CARGO_PKG_VERSION"),
                    "updater": {"enabled": true, "job": job},
                }))
            }
            "adminSelfPlayStatus" => {
                if let Err(o) = self.sessions.require_staff(caller, 2).await {
                    return o;
                }
                let st = self.state.lock().unwrap();
                Outcome::Result(json!({
                    "installed": false,
                    "paused": st.selfplay_paused,
                    "quietUtc": st.selfplay_quiet_utc,
                    "cpuMax": st.selfplay_cpu_max,
                    "gamesMax": st.selfplay_games_max,
                    "jobs": st.selfplay_jobs,
                    "chunks": [],
                }))
            }
            "adminSelfPlaySet" => {
                if let Err(o) = self.sessions.require_staff(caller, 2).await {
                    return o;
                }
                let mut st = self.state.lock().unwrap();
                st.selfplay_paused = p.first().and_then(Value::as_bool).unwrap_or(false);
                if let Some(q) = p.get(1).and_then(Value::as_str) {
                    st.selfplay_quiet_utc = q.trim().to_string();
                }
                if let Some(c) = p.get(2).and_then(Value::as_i64) {
                    st.selfplay_cpu_max = c.clamp(5, 200);
                }
                if let Some(g) = p.get(3).and_then(Value::as_i64) {
                    st.selfplay_games_max = g.clamp(0, 50);
                }
                if let Some(j) = p.get(4).and_then(Value::as_i64) {
                    st.selfplay_jobs = j.clamp(1, 3);
                }
                Outcome::Result(json!({
                    "installed": false,
                    "paused": st.selfplay_paused,
                    "quietUtc": st.selfplay_quiet_utc,
                    "cpuMax": st.selfplay_cpu_max,
                    "gamesMax": st.selfplay_games_max,
                    "jobs": st.selfplay_jobs,
                    "chunks": [],
                }))
            }
            "testEndGame" | "testConcedeMatch" => {
                if !self.sessions.config.test_mode {
                    return Outcome::error(NOT_AUTHORIZED, "Test mode only");
                }
                let gid = p.first().and_then(Value::as_str).unwrap_or("");
                self.lobby.record_finished_match(gid, None, "test ended").await;
                Outcome::Result(Value::Bool(true))
            }
            _ => Outcome::error(METHOD_NOT_FOUND, "Unknown admin method"),
        }
    }
}
