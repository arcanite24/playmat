//! Stage 3C: Live Admin moderation, broadcast, server stats, updater, self-play worker,
//! and test-mode helpers (18 `Admin` RPCs).

use crate::lobby::LobbyManager;
use crate::session::{now_ms, SessionManager};
use playmat_protocol::handlers::Caller;
use playmat_protocol::jsonrpc::{Outcome, Request, INVALID_PARAMS, METHOD_NOT_FOUND, NOT_AUTHORIZED};
use serde_json::{json, Map, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::UNIX_EPOCH;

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
    "adminImageWarmStatus",
    "adminImageWarmStart",
    "adminImageWarmStop",
    "adminImageWarmSchedule",
    "testEndGame",
    "testConcedeMatch",
];

const DEFAULT_UPDATES_DIR: &str = "/opt/xmage/updates";
const DEFAULT_SELFPLAY_DIR: &str = "/opt/xmage/selfplay";
const UPDATER_HEARTBEAT_SECS: i64 = 30;
const UPDATER_REQUEST_SECS: i64 = 60;
const UPDATER_LOG_LINES: usize = 60;
const SELFPLAY_STALE_SECS: i64 = 10 * 60;
const SELFPLAY_HISTORY_LINES: usize = 5000;
const SELFPLAY_RECENT_CHUNKS: usize = 20;
const SELFPLAY_HOURS: usize = 24;
const BACKUP_STALE_HOURS: i64 = 36;

#[derive(Default)]
struct AdminLiveState {
    selfplay_paused: bool,
    selfplay_quiet_utc: String,
    selfplay_cpu_max: i64,
    selfplay_games_max: i64,
    selfplay_jobs: i64,
}

pub struct AdminLiveManager {
    sessions: Arc<SessionManager>,
    lobby: Arc<LobbyManager>,
    started_at: i64,
    updates_dir: PathBuf,
    selfplay_dir: PathBuf,
    image_warmer: Arc<crate::image_warmer::ImageWarmer>,
    state: Mutex<AdminLiveState>,
}

impl AdminLiveManager {
    pub fn new(sessions: Arc<SessionManager>, lobby: Arc<LobbyManager>) -> Arc<Self> {
        let updates_dir = env_dir("XMAGE_UPDATES_DIR", DEFAULT_UPDATES_DIR);
        let selfplay_dir = env_dir("XMAGE_SELFPLAY_DIR", DEFAULT_SELFPLAY_DIR);
        Self::with_dirs(sessions, lobby, updates_dir, selfplay_dir)
    }

    pub fn with_dirs(
        sessions: Arc<SessionManager>,
        lobby: Arc<LobbyManager>,
        updates_dir: PathBuf,
        selfplay_dir: PathBuf,
    ) -> Arc<Self> {
        let warmer_state =
            std::env::var("XMAGE_PLATFORM_DB_DIR").ok().filter(|s| !s.trim().is_empty()).map(PathBuf::from);
        let image_warmer = crate::image_warmer::ImageWarmer::from_env(warmer_state);
        Arc::new(Self {
            sessions,
            lobby,
            started_at: now_ms(),
            updates_dir,
            selfplay_dir,
            image_warmer,
            state: Mutex::new(AdminLiveState {
                selfplay_paused: false,
                selfplay_quiet_utc: String::new(),
                selfplay_cpu_max: 50,
                selfplay_games_max: 4,
                selfplay_jobs: 1,
            }),
        })
    }

    pub fn image_warmer(&self) -> Arc<crate::image_warmer::ImageWarmer> {
        self.image_warmer.clone()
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
                let (actor, actor_rank) = match self.sessions.require_staff_with_rank(caller, 1).await {
                    Ok(v) => v,
                    Err(o) => return o,
                };
                let target_sid = p.get(1).and_then(Value::as_str).unwrap_or("");
                let reason = p.get(2).and_then(Value::as_str).unwrap_or("Disconnected by staff");
                let Some(target_user) = self.sessions.session_user_by_id(target_sid) else {
                    return Outcome::Result(Value::Bool(false));
                };
                if let Err(o) = self.sessions.check_moderation_target(&actor, actor_rank, &target_user, false).await {
                    return o;
                }
                let ok = self.sessions.end_session_by_id(target_sid, reason);
                if ok {
                    self.sessions.record_audit(&actor, "user.disconnect", Some(&target_user), Some(reason), None).await;
                }
                Outcome::Result(Value::Bool(ok))
            }
            "adminMuteUser" => {
                let (actor, actor_rank) = match self.sessions.require_staff_with_rank(caller, 1).await {
                    Ok(v) => v,
                    Err(o) => return o,
                };
                let user = p.get(1).and_then(Value::as_str).unwrap_or("");
                if let Err(o) = self.sessions.check_moderation_target(&actor, actor_rank, user, false).await {
                    return o;
                }
                let minutes = p.get(2).and_then(Value::as_i64).unwrap_or(0).clamp(0, 525_600);
                self.sessions.set_muted(user, minutes).await;
                let detail = format!("{minutes}m");
                self.sessions.record_audit(&actor, "user.mute", Some(user), Some(&detail), None).await;
                Outcome::Result(Value::Bool(true))
            }
            "adminLockUser" => {
                let (actor, actor_rank) = match self.sessions.require_staff_with_rank(caller, 2).await {
                    Ok(v) => v,
                    Err(o) => return o,
                };
                let user = p.get(1).and_then(Value::as_str).unwrap_or("");
                if let Err(o) = self.sessions.check_moderation_target(&actor, actor_rank, user, true).await {
                    return o;
                }
                let minutes = p.get(2).and_then(Value::as_i64).unwrap_or(0).clamp(0, 525_600);
                self.sessions.set_locked(user, minutes).await;
                let detail = format!("{minutes}m");
                self.sessions.record_audit(&actor, "user.lock", Some(user), Some(&detail), None).await;
                Outcome::Result(Value::Bool(true))
            }
            "adminActivateUser" => {
                let (actor, actor_rank) = match self.sessions.require_staff_with_rank(caller, 2).await {
                    Ok(v) => v,
                    Err(o) => return o,
                };
                let user = p.get(1).and_then(Value::as_str).unwrap_or("");
                let active = p.get(2).and_then(Value::as_bool).unwrap_or(true);
                if let Err(o) = self.sessions.check_moderation_target(&actor, actor_rank, user, !active).await {
                    return o;
                }
                self.sessions.set_active(user, active).await;
                let action = if active { "user.activate" } else { "user.deactivate" };
                self.sessions.record_audit(&actor, action, Some(user), None, None).await;
                Outcome::Result(Value::Bool(true))
            }
            "adminToggleActivateUser" => {
                let (actor, actor_rank) = match self.sessions.require_staff_with_rank(caller, 2).await {
                    Ok(v) => v,
                    Err(o) => return o,
                };
                let user = p.get(1).and_then(Value::as_str).unwrap_or("");
                if let Err(o) = self.sessions.check_moderation_target(&actor, actor_rank, user, true).await {
                    return o;
                }
                let now_active = self.sessions.toggle_active(user).await;
                let action = if now_active { "user.activate" } else { "user.deactivate" };
                self.sessions.record_audit(&actor, action, Some(user), None, None).await;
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
                let table = self.lobby.active_tables().into_iter().find(|t| t["tableId"].as_str() == Some(tid));
                let gid = table.and_then(|t| {
                    t["games"].as_array().and_then(|g| g.first()).and_then(Value::as_str).map(str::to_string)
                });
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
                Outcome::Result(self.collect_server_stats())
            }
            "adminUpdateStatus" => {
                if let Err(o) = self.sessions.require_staff(caller, 2).await {
                    return o;
                }
                Outcome::Result(self.build_update_status())
            }
            "adminUpdateApply" => {
                let actor = match self.sessions.require_staff(caller, 3).await {
                    Ok(a) => a,
                    Err(o) => return o,
                };
                let version = p.first().and_then(Value::as_str).unwrap_or("").trim();
                if let Err(msg) = self.write_update_request("update", Some(version), &actor) {
                    return Outcome::error(INVALID_PARAMS, msg);
                }
                self.sessions.record_audit(&actor, "server.update", Some(version), None, None).await;
                Outcome::Result(self.build_update_status())
            }
            "adminUpdateRollback" => {
                let actor = match self.sessions.require_staff(caller, 3).await {
                    Ok(a) => a,
                    Err(o) => return o,
                };
                if let Err(msg) = self.write_update_request("rollback", None, &actor) {
                    return Outcome::error(INVALID_PARAMS, msg);
                }
                self.sessions.record_audit(&actor, "server.rollback", None, None, None).await;
                Outcome::Result(self.build_update_status())
            }
            "adminSelfPlayStatus" => {
                if let Err(o) = self.sessions.require_staff(caller, 2).await {
                    return o;
                }
                Outcome::Result(self.build_selfplay_view())
            }
            "adminImageWarmStatus" => {
                if let Err(o) = self.sessions.require_staff(caller, 2).await {
                    return o;
                }
                Outcome::Result(self.image_warmer.status())
            }
            "adminImageWarmStart" => {
                let actor = match self.sessions.require_staff(caller, 2).await {
                    Ok(a) => a,
                    Err(o) => return o,
                };
                let scope = p.first().and_then(Value::as_str);
                let sizes: Option<Vec<String>> = p
                    .get(1)
                    .and_then(Value::as_array)
                    .map(|arr| arr.iter().filter_map(Value::as_str).map(str::to_string).collect());
                let rate = p.get(2).and_then(Value::as_f64);
                match self.image_warmer.start(scope, sizes.as_deref(), rate) {
                    Ok(status) => {
                        self.sessions.record_audit(&actor, "images.warm.start", None, None, scope).await;
                        Outcome::Result(status)
                    }
                    Err(err) => Outcome::error(INVALID_PARAMS, err),
                }
            }
            "adminImageWarmStop" => {
                let actor = match self.sessions.require_staff(caller, 2).await {
                    Ok(a) => a,
                    Err(o) => return o,
                };
                let status = self.image_warmer.stop();
                self.sessions.record_audit(&actor, "images.warm.stop", None, None, None).await;
                Outcome::Result(status)
            }
            "adminImageWarmSchedule" => {
                let actor = match self.sessions.require_staff(caller, 2).await {
                    Ok(a) => a,
                    Err(o) => return o,
                };
                let nightly = p.first().and_then(Value::as_bool).unwrap_or(false);
                let scope = p.get(1).and_then(Value::as_str);
                let sizes: Option<Vec<String>> = p
                    .get(2)
                    .and_then(Value::as_array)
                    .map(|arr| arr.iter().filter_map(Value::as_str).map(str::to_string).collect());
                let rate = p.get(3).and_then(Value::as_f64);
                match self.image_warmer.schedule(nightly, scope, sizes.as_deref(), rate) {
                    Ok(status) => {
                        let detail = format!("nightly={nightly}");
                        self.sessions.record_audit(&actor, "images.warm.schedule", None, None, Some(&detail)).await;
                        Outcome::Result(status)
                    }
                    Err(err) => Outcome::error(INVALID_PARAMS, err),
                }
            }
            "adminSelfPlaySet" => {
                let actor = match self.sessions.require_staff(caller, 2).await {
                    Ok(a) => a,
                    Err(o) => return o,
                };
                let paused = p.first().and_then(Value::as_bool).unwrap_or(false);
                let quiet = p.get(1).and_then(Value::as_str).map(|s| s.trim().to_string());
                let cpu_max = p.get(2).and_then(Value::as_i64);
                let games_max = p.get(3).and_then(Value::as_i64);
                let jobs = p.get(4).and_then(Value::as_i64);

                if let Some(ref q) = quiet {
                    if !q.is_empty() && !quiet_hours_regex().is_match(q) {
                        return Outcome::error(
                            INVALID_PARAMS,
                            "Quiet hours are HH-HH or HH:MM-HH:MM in UTC, like 02-12",
                        );
                    }
                }
                if let Some(c) = cpu_max {
                    if !(5..=200).contains(&c) {
                        return Outcome::error(INVALID_PARAMS, "The CPU limit is 5 to 200 (percent of one core)");
                    }
                }
                if let Some(g) = games_max {
                    if !(0..=50).contains(&g) {
                        return Outcome::error(INVALID_PARAMS, "The open games limit is 0 to 50");
                    }
                }
                if let Some(j) = jobs {
                    if !(1..=3).contains(&j) {
                        return Outcome::error(INVALID_PARAMS, "Cores are 1 to 3");
                    }
                }

                {
                    let mut st = self.state.lock().unwrap();
                    st.selfplay_paused = paused;
                    if let Some(ref q) = quiet {
                        st.selfplay_quiet_utc = q.clone();
                    }
                    if let Some(c) = cpu_max {
                        st.selfplay_cpu_max = c;
                    }
                    if let Some(g) = games_max {
                        st.selfplay_games_max = g;
                    }
                    if let Some(j) = jobs {
                        st.selfplay_jobs = j;
                    }
                }

                if self.selfplay_dir.is_dir() {
                    let mut obj = Map::new();
                    obj.insert("paused".into(), json!(paused));
                    if let Some(ref q) = quiet {
                        obj.insert("quiet_utc".into(), json!(q));
                    }
                    if let Some(c) = cpu_max {
                        obj.insert("cpu_max".into(), json!(c));
                    }
                    if let Some(g) = games_max {
                        obj.insert("games_max".into(), json!(g));
                    }
                    if let Some(j) = jobs {
                        obj.insert("jobs".into(), json!(j));
                    }
                    obj.insert("by".into(), json!(actor));
                    obj.insert("at".into(), json!(now_ms() / 1000));
                    if let Err(err) = atomic_write_json(&self.selfplay_dir, "settings.json", &Value::Object(obj)) {
                        return Outcome::error(INVALID_PARAMS, format!("Can't save the settings: {err}"));
                    }
                }

                let mut detail = if paused { "paused".to_string() } else { "running".to_string() };
                if let Some(ref q) = quiet {
                    detail.push_str(&format!(", quiet {}", if q.is_empty() { "none" } else { q.as_str() }));
                }
                if let Some(c) = cpu_max {
                    detail.push_str(&format!(", cpu {c}"));
                }
                if let Some(g) = games_max {
                    detail.push_str(&format!(", games {g}"));
                }
                if let Some(j) = jobs {
                    detail.push_str(&format!(", jobs {j}"));
                }
                self.sessions.record_audit(&actor, "selfplay.settings", None, Some(&detail), None).await;
                Outcome::Result(self.build_selfplay_view())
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

    // -------------------------------------------------------------------------
    // Server Stats
    // -------------------------------------------------------------------------

    fn collect_server_stats(&self) -> Value {
        let now = now_ms();
        let uptime_ms = (now - self.started_at).max(0);
        let users = self.sessions.online_sessions().len();
        let tables = self.lobby.table_count();
        let (active_games, games_waiting) = self.lobby.game_counts();
        let host = collect_host_stats();
        let version = std::env::var("XMAGE_IMAGE_VERSION")
            .ok()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| env!("CARGO_PKG_VERSION").to_string());
        let backup = self
            .sessions
            .db_dir()
            .map(|d| d.join("backup-status.json"))
            .filter(|p| p.is_file())
            .or_else(|| {
                let p = PathBuf::from("db/backup-status.json");
                p.is_file().then_some(p)
            })
            .and_then(|p| read_backup_status(&p, now));
        let maintenance = self.sessions.maintenance_plan().map(|m| m.to_json());

        json!({
            "runtime": "rust",
            "now": now,
            "version": version,
            "uptimeMs": uptime_ms,
            "uptimeMillis": uptime_ms,
            "users": users,
            "usersOnline": users,
            "tables": tables,
            "games": active_games,
            "activeGames": active_games,
            "gamesWaiting": games_waiting,
            "memoryUsedBytes": host.memory_used_bytes,
            "memoryMaxBytes": host.memory_max_bytes,
            "heapUsed": host.memory_used_bytes,
            "heapMax": host.memory_max_bytes,
            "cpuLoad": if host.system_load >= 0.0 { host.system_load } else { 0.0 },
            "systemLoad": host.system_load,
            "processCpu": host.process_cpu,
            "processors": host.processors,
            "threads": host.threads,
            "maintenance": maintenance,
            "backup": backup,
            "largeMessages": [],
        })
    }

    // -------------------------------------------------------------------------
    // Updater state files (XMAGE_UPDATES_DIR / /opt/xmage/updates)
    // -------------------------------------------------------------------------

    fn read_updater_info(&self, now_sec: i64) -> UpdaterInfo {
        let mut info = UpdaterInfo::default();
        if !self.updates_dir.is_dir() {
            return info;
        }
        let heartbeat = read_json_file(&self.updates_dir.join("updater.json"));
        let mut hb_running_flag = false;
        if let Some(hb) = heartbeat.as_ref() {
            let at = hb.get("at").and_then(Value::as_i64).unwrap_or(0);
            if at > 0 && now_sec - at <= UPDATER_HEARTBEAT_SECS {
                info.running = true;
                info.ready = hb.get("ready").and_then(Value::as_bool).unwrap_or(false);
                info.problem = hb.get("problem").and_then(Value::as_str).map(str::to_string);
                info.version = hb.get("version").and_then(Value::as_str).map(str::to_string);
                info.current = hb.get("current").and_then(Value::as_str).map(str::to_string);
                info.previous = hb.get("previous").and_then(Value::as_str).map(str::to_string);
                hb_running_flag = hb.get("running").and_then(Value::as_bool).unwrap_or(false);
            }
        }
        info.job = read_json_file(&self.updates_dir.join("status.json"));
        let job_busy = info
            .job
            .as_ref()
            .and_then(|j| j.get("state"))
            .and_then(Value::as_str)
            .is_some_and(|s| matches!(s, "queued" | "running"));
        let pending_req = has_pending_request(&self.updates_dir.join("request.json"), now_sec);
        info.busy = job_busy || pending_req || (info.running && hb_running_flag);
        if info.job.is_some() || info.busy {
            info.log = Some(tail_lines(&self.updates_dir.join("update.log"), UPDATER_LOG_LINES));
        }
        info
    }

    fn build_update_status(&self) -> Value {
        let now_sec = now_ms() / 1000;
        let info = self.read_updater_info(now_sec);
        let current_version = std::env::var("XMAGE_IMAGE_VERSION")
            .ok()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
            .or_else(|| info.current.clone())
            .unwrap_or_else(|| env!("CARGO_PKG_VERSION").to_string());
        json!({
            "enabled": info.running,
            "currentVersion": current_version,
            "latestVersion": current_version,
            "updateAvailable": false,
            "commits": [],
            "changes": [],
            "updater": {
                "enabled": info.running,
                "running": info.running,
                "ready": info.ready,
                "problem": info.problem,
                "version": info.version,
                "current": info.current,
                "previous": info.previous,
                "job": info.job,
                "busy": info.busy,
                "log": info.log,
            },
        })
    }

    fn write_update_request(&self, action: &str, tag: Option<&str>, actor: &str) -> Result<String, String> {
        let mut resolved_tag: Option<String> = None;
        if action == "update" {
            let raw = tag.unwrap_or("");
            let normalized = normalize_update_tag(raw);
            if !update_tag_regex().is_match(&normalized) {
                return Err(format!("'{raw}' isn't a version the updater accepts"));
            }
            resolved_tag = Some(normalized);
        } else if action != "rollback" {
            return Err(format!("unknown action {action}"));
        }
        let now_sec = now_ms() / 1000;
        let info = self.read_updater_info(now_sec);
        if !info.running {
            return Err(
                "The updater isn't running. Turn it on first (COMPOSE_PROFILES=updater, see the README).".into()
            );
        }
        if !info.ready {
            return Err(info.problem.unwrap_or_else(|| "The updater can't update this server.".into()));
        }
        if info.busy {
            return Err("An update is already under way.".into());
        }
        if action == "rollback" && info.previous.as_deref().is_none_or(str::is_empty) {
            return Err("There's no earlier version to go back to.".into());
        }
        let id = uuid::Uuid::new_v4().to_string();
        let req = json!({
            "id": id,
            "action": action,
            "tag": if action == "update" { resolved_tag.map(Value::String).unwrap_or(Value::Null) } else { Value::Null },
            "by": actor,
            "at": now_sec,
        });
        atomic_write_json(&self.updates_dir, "request.json", &req)
            .map_err(|e| format!("Can't reach the updater: {e}"))?;
        Ok(id)
    }

    // -------------------------------------------------------------------------
    // Self-play worker state files (XMAGE_SELFPLAY_DIR / /opt/xmage/selfplay)
    // -------------------------------------------------------------------------

    fn build_selfplay_view(&self) -> Value {
        let installed = self.selfplay_dir.is_dir();
        if !installed {
            let st = self.state.lock().unwrap();
            return json!({
                "installed": false,
                "running": false,
                "updatedAt": Value::Null,
                "state": Value::Null,
                "detail": Value::Null,
                "job": Value::Null,
                "effective": Value::Null,
                "console": Value::Null,
                "paused": st.selfplay_paused,
                "quietUtc": st.selfplay_quiet_utc,
                "cpuMax": st.selfplay_cpu_max,
                "gamesMax": st.selfplay_games_max,
                "jobs": st.selfplay_jobs,
                "spoolMb": Value::Null,
                "chunksWaiting": Value::Null,
                "totals": Value::Null,
                "games24h": 0,
                "games7d": 0,
                "chunksDone24h": 0,
                "chunksStopped24h": 0,
                "seconds24h": 0,
                "hours": [],
                "recent": [],
                "chunks": [],
                "trainer": Value::Null,
            });
        }

        let now_sec = now_ms() / 1000;
        let worker = read_json_file(&self.selfplay_dir.join("worker.json"));
        let mut updated_at: Option<i64> = None;
        let mut running = false;
        let mut state = Value::Null;
        let mut detail = Value::Null;
        let mut job = Value::Null;
        let mut effective = Value::Null;
        let mut spool_mb = Value::Null;
        let mut chunks_waiting = Value::Null;
        let mut totals = Value::Null;

        if let Some(w) = worker.as_ref() {
            updated_at = w.get("at").and_then(parse_timestamp_secs);
            running = updated_at.is_some_and(|t| now_sec - t <= SELFPLAY_STALE_SECS);
            if let Some(v) = w.get("state") {
                state = v.clone();
            }
            if let Some(v) = w.get("detail") {
                detail = v.clone();
            }
            if let Some(v) = w.get("job") {
                job = v.clone();
            }
            if let Some(v) = w.get("settings") {
                effective = v.clone();
            }
            if let Some(v) = w.get("spoolMb") {
                spool_mb = v.clone();
            }
            if let Some(v) = w.get("chunksWaiting") {
                chunks_waiting = v.clone();
            }
            if let Some(v) = w.get("totals") {
                totals = v.clone();
            }
        }

        let console = read_json_file(&self.selfplay_dir.join("settings.json")).map(|s| {
            json!({
                "paused": s.get("paused").cloned().unwrap_or(Value::Null),
                "quietUtc": s.get("quiet_utc").or_else(|| s.get("quietUtc")).cloned().unwrap_or(Value::Null),
                "cpuMax": s.get("cpu_max").or_else(|| s.get("cpuMax")).cloned().unwrap_or(Value::Null),
                "gamesMax": s.get("games_max").or_else(|| s.get("gamesMax")).cloned().unwrap_or(Value::Null),
                "jobs": s.get("jobs").cloned().unwrap_or(Value::Null),
                "by": s.get("by").cloned().unwrap_or(Value::Null),
                "at": s.get("at").cloned().unwrap_or(Value::Null),
            })
        });

        // Summarize history.jsonl
        let history_lines = tail_lines(&self.selfplay_dir.join("history.jsonl"), SELFPLAY_HISTORY_LINES);
        let first_hour = (now_sec / 3600 - (SELFPLAY_HOURS as i64 - 1)) * 3600;
        let mut hours: Vec<(i64, i64, i64, i64)> =
            (0..SELFPLAY_HOURS).map(|i| (first_hour + (i as i64) * 3600, 0, 0, 0)).collect();
        let mut parsed_chunks: Vec<Value> = Vec::new();
        let mut games_24h = 0i64;
        let mut games_7d = 0i64;
        let mut chunks_done_24h = 0i64;
        let mut chunks_stopped_24h = 0i64;
        let mut seconds_24h = 0i64;

        for line in history_lines {
            let Ok(h) = serde_json::from_str::<Value>(&line) else {
                continue;
            };
            let Some(at) = h.get("at").and_then(parse_timestamp_secs) else {
                continue;
            };
            let outcome = h.get("outcome").and_then(Value::as_str).unwrap_or("");
            let done = outcome == "done";
            let games = h.get("games").and_then(Value::as_i64).unwrap_or(0).max(0);
            let seconds = h.get("seconds").and_then(Value::as_i64).unwrap_or(0).max(0);
            let reason = h.get("reason").and_then(Value::as_str).filter(|s| !s.is_empty());

            if at > now_sec - 7 * 86_400 && done {
                games_7d += games;
            }
            if at > now_sec - 86_400 {
                seconds_24h += seconds;
                if done {
                    games_24h += games;
                    chunks_done_24h += 1;
                } else {
                    chunks_stopped_24h += 1;
                }
            }
            if at >= first_hour && at < first_hour + (SELFPLAY_HOURS as i64) * 3600 {
                let idx = ((at - first_hour) / 3600) as usize;
                if let Some(bucket) = hours.get_mut(idx) {
                    if done {
                        bucket.1 += games;
                        bucket.2 += 1;
                    } else {
                        bucket.3 += 1;
                    }
                }
            }
            parsed_chunks.push(json!({
                "at": at,
                "job": h.get("job").cloned().unwrap_or(Value::Null),
                "chunk": h.get("chunk").cloned().unwrap_or(Value::Null),
                "outcome": outcome,
                "games": games,
                "seconds": seconds,
                "reason": reason,
            }));
        }
        let recent: Vec<Value> = parsed_chunks.into_iter().rev().take(SELFPLAY_RECENT_CHUNKS).collect();
        let hours_json: Vec<Value> = hours
            .into_iter()
            .map(|(start, games, chunks_done, chunks_stopped)| {
                json!({
                    "start": start,
                    "games": games,
                    "chunksDone": chunks_done,
                    "chunksStopped": chunks_stopped,
                })
            })
            .collect();

        // Read trainer.json if present
        let trainer = read_json_file(&self.selfplay_dir.join("trainer.json")).map(|t| {
            let mut history: Vec<Value> = t
                .get("history")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter(|item| item.is_object())
                        .map(|r| {
                            json!({
                                "round": r.get("round").cloned().unwrap_or(Value::Null),
                                "accepted": r.get("accepted").cloned().unwrap_or(Value::Null),
                                "elo": r.get("elo").cloned().unwrap_or(Value::Null),
                                "remoteGames": r.get("remote_games").or_else(|| r.get("remoteGames")).cloned().unwrap_or(Value::Null),
                                "selfplaySeconds": r.get("selfplay_s").or_else(|| r.get("selfplaySeconds")).cloned().unwrap_or(Value::Null),
                                "trainSeconds": r.get("train_s").or_else(|| r.get("trainSeconds")).cloned().unwrap_or(Value::Null),
                                "sprtSeconds": r.get("sprt_s").or_else(|| r.get("sprtSeconds")).cloned().unwrap_or(Value::Null),
                            })
                        })
                        .collect()
                })
                .unwrap_or_default();
            history.reverse();
            json!({
                "run": t.get("run").cloned().unwrap_or(Value::Null),
                "round": t.get("round").cloned().unwrap_or(Value::Null),
                "rounds": t.get("rounds").cloned().unwrap_or(Value::Null),
                "phase": t.get("phase").cloned().unwrap_or(Value::Null),
                "at": t.get("at").and_then(parse_timestamp_secs),
                "localGames": t.get("local_games").or_else(|| t.get("localGames")).cloned().unwrap_or(Value::Null),
                "remoteGames": t.get("remote_games").or_else(|| t.get("remoteGames")).cloned().unwrap_or(Value::Null),
                "history": history,
            })
        });

        let st = self.state.lock().unwrap();
        let paused = console
            .as_ref()
            .and_then(|c| c.get("paused"))
            .and_then(Value::as_bool)
            .or_else(|| effective.get("paused").and_then(Value::as_bool))
            .unwrap_or(st.selfplay_paused);
        let quiet_utc = console
            .as_ref()
            .and_then(|c| c.get("quietUtc"))
            .and_then(Value::as_str)
            .or_else(|| effective.get("quietUtc").and_then(Value::as_str))
            .map(str::to_string)
            .unwrap_or_else(|| st.selfplay_quiet_utc.clone());
        let cpu_max = console
            .as_ref()
            .and_then(|c| c.get("cpuMax"))
            .and_then(Value::as_i64)
            .or_else(|| effective.get("cpuMax").and_then(Value::as_i64))
            .unwrap_or(st.selfplay_cpu_max);
        let games_max = console
            .as_ref()
            .and_then(|c| c.get("gamesMax"))
            .and_then(Value::as_i64)
            .or_else(|| effective.get("gamesMax").and_then(Value::as_i64))
            .unwrap_or(st.selfplay_games_max);
        let jobs = console
            .as_ref()
            .and_then(|c| c.get("jobs"))
            .and_then(Value::as_i64)
            .or_else(|| effective.get("jobs").and_then(Value::as_i64))
            .unwrap_or(st.selfplay_jobs);

        json!({
            "installed": true,
            "running": running,
            "updatedAt": updated_at,
            "state": state,
            "detail": detail,
            "job": job,
            "effective": effective,
            "console": console,
            "paused": paused,
            "quietUtc": quiet_utc,
            "cpuMax": cpu_max,
            "gamesMax": games_max,
            "jobs": jobs,
            "spoolMb": spool_mb,
            "chunksWaiting": chunks_waiting,
            "totals": totals,
            "games24h": games_24h,
            "games7d": games_7d,
            "chunksDone24h": chunks_done_24h,
            "chunksStopped24h": chunks_stopped_24h,
            "seconds24h": seconds_24h,
            "hours": hours_json,
            "recent": recent,
            "chunks": recent,
            "trainer": trainer,
        })
    }
}

#[derive(Default)]
struct UpdaterInfo {
    running: bool,
    ready: bool,
    problem: Option<String>,
    version: Option<String>,
    current: Option<String>,
    previous: Option<String>,
    job: Option<Value>,
    busy: bool,
    log: Option<Vec<String>>,
}

struct HostStats {
    memory_used_bytes: u64,
    memory_max_bytes: u64,
    system_load: f64,
    process_cpu: f64,
    processors: usize,
    threads: u64,
}

fn collect_host_stats() -> HostStats {
    let processors = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1);
    let mut memory_used_bytes = 0u64;
    let mut memory_max_bytes = 0u64;
    let mut system_load = -1.0f64;
    let mut process_cpu = -1.0f64;
    let mut threads = 0u64;

    // Linux procfs + cgroup v2 fast path
    if let Ok(status) = fs::read_to_string("/proc/self/status") {
        for line in status.lines() {
            if let Some(rest) = line.strip_prefix("VmRSS:") {
                if let Some(kb) = rest.split_whitespace().next().and_then(|s| s.parse::<u64>().ok()) {
                    memory_used_bytes = kb.saturating_mul(1024);
                }
            } else if let Some(rest) = line.strip_prefix("Threads:") {
                if let Some(n) = rest.split_whitespace().next().and_then(|s| s.parse::<u64>().ok()) {
                    threads = n;
                }
            }
        }
    }
    if let Ok(cgroup_max) = fs::read_to_string("/sys/fs/cgroup/memory.max") {
        if let Ok(bytes) = cgroup_max.trim().parse::<u64>() {
            memory_max_bytes = bytes;
        }
    }
    if memory_max_bytes == 0 {
        if let Ok(meminfo) = fs::read_to_string("/proc/meminfo") {
            for line in meminfo.lines() {
                if let Some(rest) = line.strip_prefix("MemTotal:") {
                    if let Some(kb) = rest.split_whitespace().next().and_then(|s| s.parse::<u64>().ok()) {
                        memory_max_bytes = kb.saturating_mul(1024);
                    }
                    break;
                }
            }
        }
    }
    if let Ok(loadavg) = fs::read_to_string("/proc/loadavg") {
        if let Some(first) = loadavg.split_whitespace().next().and_then(|s| s.parse::<f64>().ok()) {
            system_load = first;
        }
    }

    // macOS / POSIX fallback when /proc is absent
    if memory_used_bytes == 0 {
        let pid = std::process::id().to_string();
        if let Ok(out) = std::process::Command::new("ps").args(["-o", "rss=,%cpu=", "-p", &pid]).output() {
            if out.status.success() {
                let text = String::from_utf8_lossy(&out.stdout);
                let mut parts = text.split_whitespace();
                if let Some(kb) = parts.next().and_then(|s| s.parse::<u64>().ok()) {
                    memory_used_bytes = kb.saturating_mul(1024);
                }
                if let Some(pct) = parts.next().and_then(|s| s.parse::<f64>().ok()) {
                    process_cpu = (pct / 100.0).max(0.0);
                }
            }
        }
    }
    if memory_max_bytes == 0 {
        if let Ok(out) = std::process::Command::new("sysctl").args(["-n", "hw.memsize"]).output() {
            if out.status.success() {
                if let Ok(bytes) = String::from_utf8_lossy(&out.stdout).trim().parse::<u64>() {
                    memory_max_bytes = bytes;
                }
            }
        }
    }
    if system_load < 0.0 {
        if let Ok(out) = std::process::Command::new("sysctl").args(["-n", "vm.loadavg"]).output() {
            if out.status.success() {
                let text = String::from_utf8_lossy(&out.stdout);
                for tok in text.split_whitespace() {
                    if let Ok(v) = tok.parse::<f64>() {
                        system_load = v;
                        break;
                    }
                }
            }
        }
    }

    HostStats { memory_used_bytes, memory_max_bytes, system_load, process_cpu, processors, threads }
}

fn read_backup_status(path: &Path, now_ms: i64) -> Option<Value> {
    let raw = fs::read_to_string(path).ok()?;
    let Ok(mut val) = serde_json::from_str::<Value>(&raw) else {
        return Some(json!({ "problem": "The backup status can't be read" }));
    };
    let ok = val.get("ok").and_then(Value::as_bool).unwrap_or(false);
    let name = val.get("name").and_then(Value::as_str).unwrap_or("");
    let last_ok_at = val.get("lastOkAt").and_then(Value::as_i64).unwrap_or(0);
    let problem = if !ok {
        if name.is_empty() {
            Some("The last backup failed".to_string())
        } else {
            Some(format!("The last backup failed ({name})"))
        }
    } else if last_ok_at <= 0 {
        Some("No backup has worked yet".to_string())
    } else {
        let hours = (now_ms - last_ok_at * 1000) / (3600 * 1000);
        if hours > BACKUP_STALE_HOURS {
            Some(format!("The last good backup is {hours} hours old"))
        } else {
            None
        }
    };
    if let Some(obj) = val.as_object_mut() {
        obj.insert("problem".into(), problem.map(Value::String).unwrap_or(Value::Null));
    }
    Some(val)
}

fn env_dir(key: &str, default: &str) -> PathBuf {
    std::env::var(key)
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(default))
}

fn normalize_update_tag(raw: &str) -> String {
    let trimmed = raw.trim();
    static DISPLAY_RE: OnceLock<regex::Regex> = OnceLock::new();
    let re = DISPLAY_RE.get_or_init(|| {
        regex::Regex::new(r"^v[0-9]+\.[0-9]+\.[0-9]+(?:-[A-Za-z0-9.]+)?\+([0-9a-f]{7,40})$")
            .expect("valid display sha regex")
    });
    if let Some(caps) = re.captures(trimmed) {
        format!("sha-{}", &caps[1])
    } else {
        trimmed.to_string()
    }
}

fn update_tag_regex() -> &'static regex::Regex {
    static RE: OnceLock<regex::Regex> = OnceLock::new();
    RE.get_or_init(|| {
        regex::Regex::new(r"^(v[0-9]+\.[0-9]+\.[0-9]+(-[A-Za-z0-9.]+)?|sha-[0-9a-f]{7,40}|master|latest)$")
            .expect("valid update tag regex")
    })
}

fn quiet_hours_regex() -> &'static regex::Regex {
    static RE: OnceLock<regex::Regex> = OnceLock::new();
    RE.get_or_init(|| {
        regex::Regex::new(r"^([01][0-9]|2[0-3])(:[0-5][0-9])?-([01][0-9]|2[0-3])(:[0-5][0-9])?$")
            .expect("valid quiet hours regex")
    })
}

fn read_json_file(path: &Path) -> Option<Value> {
    if !path.is_file() {
        return None;
    }
    let text = fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}

fn has_pending_request(path: &Path, now_sec: i64) -> bool {
    let Ok(meta) = fs::metadata(path) else {
        return false;
    };
    if !meta.is_file() {
        return false;
    }
    let Ok(mtime) = meta.modified() else {
        return false;
    };
    let Ok(dur) = mtime.duration_since(UNIX_EPOCH) else {
        return false;
    };
    now_sec - (dur.as_secs() as i64) <= UPDATER_REQUEST_SECS
}

fn tail_lines(path: &Path, max_lines: usize) -> Vec<String> {
    if !path.is_file() {
        return Vec::new();
    }
    let Ok(text) = fs::read_to_string(path) else {
        return Vec::new();
    };
    let lines: Vec<String> = text.lines().filter(|l| !l.is_empty()).map(str::to_string).collect();
    if lines.len() <= max_lines {
        lines
    } else {
        lines[lines.len() - max_lines..].to_vec()
    }
}

fn atomic_write_json(dir: &Path, name: &str, val: &Value) -> std::io::Result<()> {
    fs::create_dir_all(dir)?;
    let text = serde_json::to_string_pretty(val).unwrap_or_else(|_| "{}".into());
    let tmp = dir.join(format!(".{name}.tmp"));
    fs::write(&tmp, text.as_bytes())?;
    fs::rename(&tmp, dir.join(name))?;
    Ok(())
}

fn parse_timestamp_secs(v: &Value) -> Option<i64> {
    if let Some(n) = v.as_i64() {
        return Some(n);
    }
    let s = v.as_str()?.trim();
    if let Ok(n) = s.parse::<i64>() {
        return Some(n);
    }
    parse_iso8601_utc_secs(s)
}

fn parse_iso8601_utc_secs(s: &str) -> Option<i64> {
    let s = s.strip_suffix('Z').or_else(|| s.strip_suffix("+00:00")).or_else(|| s.strip_suffix("z"))?;
    let (date, time_full) = s.split_once('T').or_else(|| s.split_once(' '))?;
    let time = time_full.split('.').next().unwrap_or(time_full);
    let mut d = date.split('-');
    let y: i64 = d.next()?.parse().ok()?;
    let m: u32 = d.next()?.parse().ok()?;
    let day: u32 = d.next()?.parse().ok()?;
    let mut t = time.split(':');
    let hh: i64 = t.next()?.parse().ok()?;
    let mm: i64 = t.next()?.parse().ok()?;
    let ss: i64 = t.next()?.parse().ok()?;
    if !(1..=12).contains(&m)
        || !(1..=31).contains(&day)
        || !(0..24).contains(&hh)
        || !(0..60).contains(&mm)
        || !(0..=60).contains(&ss)
    {
        return None;
    }
    let y_adj = y - if m <= 2 { 1 } else { 0 };
    let era = if y_adj >= 0 { y_adj } else { y_adj - 399 } / 400;
    let yoe = (y_adj - era * 400) as u64;
    let m64 = m as u64;
    let d64 = day as u64;
    let doy = (153 * (if m64 > 2 { m64 - 3 } else { m64 + 9 }) + 2) / 5 + d64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146097 + doe as i64 - 719468;
    Some(days * 86_400 + hh * 3600 + mm * 60 + ss)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::EventManager;
    use crate::session::ServerConfig;

    fn req(method: &str, params: Vec<Value>) -> Request {
        Request { id: Some(json!(1)), method: method.into(), params }
    }

    fn owner_caller() -> Caller {
        Caller {
            user: Some("Owner".into()),
            account: true,
            admin: false,
            ip: "127.0.0.1".into(),
            connection: 1,
            ..Caller::default()
        }
    }

    #[tokio::test]
    async fn admin_server_stats_reports_real_host_and_session_metrics() {
        let dir = std::env::temp_dir().join(format!("playmat-stats-test-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let now_sec = now_ms() / 1000;
        fs::write(
            dir.join("backup-status.json"),
            json!({
                "at": now_sec,
                "ok": true,
                "name": "backup-2026.tar.gz",
                "size": "12M",
                "lastOkAt": now_sec - 3600
            })
            .to_string(),
        )
        .unwrap();

        let cfg = ServerConfig { accounts: true, owner: "Owner".into(), ..ServerConfig::default() };
        let sessions = SessionManager::open_dir(&dir, cfg).await.unwrap();
        let events = EventManager::new();
        let lobby = LobbyManager::in_memory(sessions.clone(), events).await.unwrap();
        let admin = AdminLiveManager::with_dirs(
            sessions.clone(),
            lobby,
            dir.join("missing-updates"),
            dir.join("missing-selfplay"),
        );

        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        sessions.register_connection(10, "127.0.0.1", tx);
        let c10 = Caller { ip: "127.0.0.1".into(), connection: 10, ..Caller::default() };
        assert_eq!(
            sessions
                .call(
                    &c10,
                    &req(
                        "authRegister",
                        vec![json!("s10"), json!("Alice"), json!("password123"), json!("alice@example.com")]
                    )
                )
                .await,
            Outcome::Result(json!(true))
        );
        assert_eq!(
            sessions.call(&c10, &req("connectUser", vec![json!("Alice"), json!("password123"), json!("s10")])).await,
            Outcome::Result(json!(true))
        );

        let Outcome::Result(stats) = admin.call(&owner_caller(), &req("adminServerStats", vec![])).await else {
            panic!("expected server stats");
        };
        assert_eq!(stats["runtime"], "rust");
        assert_eq!(stats["users"], 1);
        assert_eq!(stats["usersOnline"], 1);
        assert!(stats["processors"].as_u64().unwrap_or(0) >= 1);
        assert!(stats["memoryUsedBytes"].as_u64().unwrap_or(0) > 0);
        assert!(stats["memoryMaxBytes"].as_u64().unwrap_or(0) > 0);
        assert_eq!(stats["backup"]["ok"], true);
        assert!(stats["backup"]["problem"].is_null());

        let _ = fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn admin_update_status_apply_rollback_and_absent_fallback() {
        let dir = std::env::temp_dir().join(format!("playmat-updates-test-{}", uuid::Uuid::new_v4()));
        let updates_dir = dir.join("updates");
        let selfplay_dir = dir.join("selfplay");

        let cfg = ServerConfig { accounts: true, owner: "Owner".into(), ..ServerConfig::default() };
        let sessions = SessionManager::in_memory(cfg).await.unwrap();
        let events = EventManager::new();
        let lobby = LobbyManager::in_memory(sessions.clone(), events).await.unwrap();
        let admin = AdminLiveManager::with_dirs(sessions, lobby, updates_dir.clone(), selfplay_dir);
        let owner = owner_caller();

        // 1. Absent directory fallback
        let Outcome::Result(absent) = admin.call(&owner, &req("adminUpdateStatus", vec![])).await else {
            panic!("expected update status");
        };
        assert_eq!(absent["updater"]["running"], false);
        assert_eq!(absent["updater"]["enabled"], false);
        let apply_absent = admin.call(&owner, &req("adminUpdateApply", vec![json!("v1.2.0")])).await;
        assert!(matches!(apply_absent, Outcome::Error { .. }));

        // 2. Present updates dir with fresh heartbeat, status, and log
        fs::create_dir_all(&updates_dir).unwrap();
        let now_sec = now_ms() / 1000;
        fs::write(
            updates_dir.join("updater.json"),
            json!({
                "version": "1.0.0",
                "project": "playmat",
                "ready": true,
                "problem": Value::Null,
                "current": "v1.0.0",
                "previous": "v0.9.0",
                "running": false,
                "at": now_sec
            })
            .to_string(),
        )
        .unwrap();
        fs::write(
            updates_dir.join("status.json"),
            json!({
                "id": "job-1",
                "action": "update",
                "tag": "v1.0.0",
                "state": "ok",
                "step": "done"
            })
            .to_string(),
        )
        .unwrap();
        fs::write(updates_dir.join("update.log"), "line one\nline two\n").unwrap();

        let Outcome::Result(status) = admin.call(&owner, &req("adminUpdateStatus", vec![])).await else {
            panic!("expected update status");
        };
        assert_eq!(status["updater"]["running"], true);
        assert_eq!(status["updater"]["ready"], true);
        assert_eq!(status["updater"]["current"], "v1.0.0");
        assert_eq!(status["updater"]["previous"], "v0.9.0");
        assert_eq!(status["updater"]["job"]["state"], "ok");
        assert_eq!(status["updater"]["log"].as_array().unwrap().len(), 2);

        // 3. Invalid tag rejected
        let bad_tag = admin.call(&owner, &req("adminUpdateApply", vec![json!("not a tag!")])).await;
        assert!(matches!(bad_tag, Outcome::Error { .. }));

        // 4. Valid apply writes request.json and marks busy
        let Outcome::Result(applied) = admin.call(&owner, &req("adminUpdateApply", vec![json!("v1.1.0")])).await else {
            panic!("expected update apply result");
        };
        assert_eq!(applied["updater"]["busy"], true);
        let req_json: Value =
            serde_json::from_str(&fs::read_to_string(updates_dir.join("request.json")).unwrap()).unwrap();
        assert_eq!(req_json["action"], "update");
        assert_eq!(req_json["tag"], "v1.1.0");
        assert_eq!(req_json["by"], "Owner");

        // 5. Concurrent request rejected while request.json is pending
        let busy_err = admin.call(&owner, &req("adminUpdateRollback", vec![])).await;
        assert!(matches!(busy_err, Outcome::Error { .. }));

        // 6. Clear request.json and test master display version normalization (v0.4.0+<sha> -> sha-<sha>, #604)
        fs::remove_file(updates_dir.join("request.json")).unwrap();
        let Outcome::Result(_) = admin.call(&owner, &req("adminUpdateApply", vec![json!("v0.4.0+1cc9a92")])).await
        else {
            panic!("expected master display version apply to succeed");
        };
        let norm_json: Value =
            serde_json::from_str(&fs::read_to_string(updates_dir.join("request.json")).unwrap()).unwrap();
        assert_eq!(norm_json["tag"], "sha-1cc9a92");

        // 7. Clear request.json and test rollback
        fs::remove_file(updates_dir.join("request.json")).unwrap();
        let Outcome::Result(rolled) = admin.call(&owner, &req("adminUpdateRollback", vec![])).await else {
            panic!("expected update rollback result");
        };
        assert_eq!(rolled["updater"]["busy"], true);
        let rb_json: Value =
            serde_json::from_str(&fs::read_to_string(updates_dir.join("request.json")).unwrap()).unwrap();
        assert_eq!(rb_json["action"], "rollback");
        assert!(rb_json["tag"].is_null());

        let _ = fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn admin_selfplay_status_set_and_absent_fallback() {
        let dir = std::env::temp_dir().join(format!("playmat-selfplay-test-{}", uuid::Uuid::new_v4()));
        let updates_dir = dir.join("updates");
        let selfplay_dir = dir.join("selfplay");

        let cfg = ServerConfig { accounts: true, owner: "Owner".into(), ..ServerConfig::default() };
        let sessions = SessionManager::in_memory(cfg).await.unwrap();
        let events = EventManager::new();
        let lobby = LobbyManager::in_memory(sessions.clone(), events).await.unwrap();
        let admin = AdminLiveManager::with_dirs(sessions, lobby, updates_dir, selfplay_dir.clone());
        let owner = owner_caller();

        // 1. Absent directory clean fallback
        let Outcome::Result(absent) = admin.call(&owner, &req("adminSelfPlayStatus", vec![])).await else {
            panic!("expected selfplay status");
        };
        assert_eq!(absent["installed"], false);
        assert_eq!(absent["running"], false);

        // Validation rejects invalid quiet hours or out-of-range limits
        let bad_quiet = admin.call(&owner, &req("adminSelfPlaySet", vec![json!(false), json!("25-99")])).await;
        assert!(matches!(bad_quiet, Outcome::Error { .. }));
        let bad_jobs = admin
            .call(&owner, &req("adminSelfPlaySet", vec![json!(false), json!("02-12"), json!(80), json!(4), json!(9)]))
            .await;
        assert!(matches!(bad_jobs, Outcome::Error { .. }));

        // Fallback in-memory update works cleanly when dir absent
        let Outcome::Result(fb_set) = admin
            .call(&owner, &req("adminSelfPlaySet", vec![json!(true), json!("01-06"), json!(60), json!(8), json!(2)]))
            .await
        else {
            panic!("expected fallback selfplay set");
        };
        assert_eq!(fb_set["installed"], false);
        assert_eq!(fb_set["paused"], true);
        assert_eq!(fb_set["quietUtc"], "01-06");

        // 2. Present selfplay dir with worker.json, history.jsonl, trainer.json
        fs::create_dir_all(&selfplay_dir).unwrap();
        let now_sec = now_ms() / 1000;
        fs::write(
            selfplay_dir.join("worker.json"),
            json!({
                "at": now_sec,
                "state": "playing",
                "detail": "chunk 4",
                "job": {"id": "j1", "image": "playmat-selfplay", "tag": 3, "seedBase": 100},
                "settings": {"paused": false, "quietUtc": "", "cpuMax": 90, "gamesMax": 6, "jobs": 2, "chunkGames": 32},
                "spoolMb": 42,
                "chunksWaiting": 1,
                "totals": {"games": 128, "chunksDone": 4, "chunksStopped": 1}
            })
            .to_string(),
        )
        .unwrap();
        let h1 =
            json!({"at": now_sec - 7200, "job": "j1", "chunk": "c1", "outcome": "done", "games": 32, "seconds": 120});
        let h2 = json!({"at": now_sec - 600, "job": "j1", "chunk": "c2", "outcome": "stopped", "games": 0, "seconds": 30, "reason": "busy"});
        fs::write(selfplay_dir.join("history.jsonl"), format!("{h1}\nnot-json\n{h2}\n")).unwrap();
        fs::write(
            selfplay_dir.join("trainer.json"),
            json!({
                "run": "run-1",
                "round": 2,
                "rounds": 10,
                "phase": "selfplay",
                "at": now_sec,
                "local_games": 500,
                "remote_games": 320,
                "history": [
                    {"round": 1, "accepted": true, "elo": "+4.1", "remote_games": 160, "selfplay_s": 600, "train_s": 120, "sprt_s": 90},
                    {"round": 2, "accepted": false, "elo": "-1.0", "remote_games": 160, "selfplay_s": 580, "train_s": 110, "sprt_s": 85}
                ]
            })
            .to_string(),
        )
        .unwrap();

        let Outcome::Result(live) = admin.call(&owner, &req("adminSelfPlayStatus", vec![])).await else {
            panic!("expected live selfplay status");
        };
        assert_eq!(live["installed"], true);
        assert_eq!(live["running"], true);
        assert_eq!(live["state"], "playing");
        assert_eq!(live["games24h"], 32);
        assert_eq!(live["games7d"], 32);
        assert_eq!(live["chunksDone24h"], 1);
        assert_eq!(live["chunksStopped24h"], 1);
        assert_eq!(live["hours"].as_array().unwrap().len(), 24);
        assert_eq!(live["recent"][0]["chunk"], "c2");
        assert_eq!(live["recent"][1]["chunk"], "c1");
        assert_eq!(live["trainer"]["round"], 2);
        assert_eq!(live["trainer"]["history"][0]["round"], 2);

        // 3. adminSelfPlaySet writes settings.json atomically and status reflects it
        let Outcome::Result(saved) = admin
            .call(&owner, &req("adminSelfPlaySet", vec![json!(true), json!("02-12"), json!(80), json!(10), json!(2)]))
            .await
        else {
            panic!("expected saved selfplay view");
        };
        assert_eq!(saved["installed"], true);
        assert_eq!(saved["paused"], true);
        assert_eq!(saved["console"]["paused"], true);
        assert_eq!(saved["console"]["quietUtc"], "02-12");
        assert_eq!(saved["console"]["cpuMax"], 80);
        assert_eq!(saved["console"]["gamesMax"], 10);
        assert_eq!(saved["console"]["jobs"], 2);
        assert_eq!(saved["console"]["by"], "Owner");

        let disk_settings: Value =
            serde_json::from_str(&fs::read_to_string(selfplay_dir.join("settings.json")).unwrap()).unwrap();
        assert_eq!(disk_settings["paused"], true);
        assert_eq!(disk_settings["quiet_utc"], "02-12");
        assert_eq!(disk_settings["cpu_max"], 80);
        assert_eq!(disk_settings["games_max"], 10);
        assert_eq!(disk_settings["jobs"], 2);

        let _ = fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn moderation_enforces_rank_hierarchy_self_guard_clamp_and_audit() {
        let cfg = ServerConfig { accounts: true, owner: "Owner".into(), ..ServerConfig::default() };
        let sessions = SessionManager::in_memory(cfg).await.unwrap();
        let events = EventManager::new();
        let lobby = LobbyManager::in_memory(sessions.clone(), events).await.unwrap();
        let admin = AdminLiveManager::new(sessions.clone(), lobby);

        let (tx_mod, _rx_mod) = tokio::sync::mpsc::unbounded_channel();
        let (tx_adm, _rx_adm) = tokio::sync::mpsc::unbounded_channel();
        let (tx_usr, _rx_usr) = tokio::sync::mpsc::unbounded_channel();
        let (tx_own, _rx_own) = tokio::sync::mpsc::unbounded_channel();
        sessions.register_connection(1, "127.0.0.1", tx_own);
        sessions.register_connection(2, "127.0.0.2", tx_adm);
        sessions.register_connection(3, "127.0.0.3", tx_mod);
        sessions.register_connection(4, "127.0.0.4", tx_usr);

        let owner = owner_caller();
        for (u, e) in [
            ("Owner", "owner@example.com"),
            ("AdminA", "admina@example.com"),
            ("AdminB", "adminb@example.com"),
            ("ModA", "moda@example.com"),
            ("Player", "player@example.com"),
        ] {
            assert_eq!(
                sessions
                    .call(&owner, &req("authRegister", vec![json!(""), json!(u), json!("password123"), json!(e)]),)
                    .await,
                Outcome::Result(json!(true))
            );
        }
        for (u, role) in [("AdminA", "admin"), ("AdminB", "admin"), ("ModA", "moderator")] {
            assert!(matches!(
                sessions.call(&owner, &req("adminStaffGrant", vec![json!(u), json!(role), json!("test")])).await,
                Outcome::Result(_)
            ));
        }

        let admin_a = Caller {
            user: Some("AdminA".into()),
            account: true,
            connection: 2,
            ip: "127.0.0.2".into(),
            ..Caller::default()
        };
        let mod_a = Caller {
            user: Some("ModA".into()),
            account: true,
            connection: 3,
            ip: "127.0.0.3".into(),
            ..Caller::default()
        };
        let player = Caller {
            user: Some("Player".into()),
            account: true,
            connection: 4,
            ip: "127.0.0.4".into(),
            ..Caller::default()
        };

        assert_eq!(
            sessions.call(&owner, &req("connectUser", vec![json!("Owner"), json!("password123")])).await,
            Outcome::Result(json!(true))
        );
        assert_eq!(
            sessions.call(&admin_a, &req("connectUser", vec![json!("AdminA"), json!("password123")])).await,
            Outcome::Result(json!(true))
        );
        assert_eq!(
            sessions.call(&player, &req("connectUser", vec![json!("Player"), json!("password123")])).await,
            Outcome::Result(json!(true))
        );
        let owner_sid = sessions.online_sessions().into_iter().find(|s| s.user_name == "Owner").unwrap().session_id;
        let player_sid = sessions.online_sessions().into_iter().find(|s| s.user_name == "Player").unwrap().session_id;

        // Moderator cannot disconnect or mute owner or admin
        assert!(matches!(
            admin.call(&mod_a, &req("adminDisconnectUser", vec![json!(""), json!(owner_sid), json!("nope")])).await,
            Outcome::Error { code: NOT_AUTHORIZED, .. }
        ));
        assert!(matches!(
            admin.call(&mod_a, &req("adminMuteUser", vec![json!(""), json!("AdminA"), json!(10)])).await,
            Outcome::Error { code: NOT_AUTHORIZED, .. }
        ));

        // Admin cannot lock/deactivate self, owner, or peer admin
        assert!(matches!(
            admin.call(&admin_a, &req("adminLockUser", vec![json!(""), json!("AdminA"), json!(10)])).await,
            Outcome::Error { code: INVALID_PARAMS, .. }
        ));
        assert!(matches!(
            admin.call(&admin_a, &req("adminActivateUser", vec![json!(""), json!("AdminA"), json!(false)])).await,
            Outcome::Error { code: INVALID_PARAMS, .. }
        ));
        assert!(matches!(
            admin.call(&admin_a, &req("adminToggleActivateUser", vec![json!(""), json!("AdminA")])).await,
            Outcome::Error { code: INVALID_PARAMS, .. }
        ));
        assert!(matches!(
            admin.call(&admin_a, &req("adminLockUser", vec![json!(""), json!("Owner"), json!(10)])).await,
            Outcome::Error { code: NOT_AUTHORIZED, .. }
        ));
        assert!(matches!(
            admin.call(&admin_a, &req("adminLockUser", vec![json!(""), json!("AdminB"), json!(10)])).await,
            Outcome::Error { code: NOT_AUTHORIZED, .. }
        ));

        // Valid moderation actions succeed and record audit entries
        assert_eq!(
            admin.call(&mod_a, &req("adminMuteUser", vec![json!(""), json!("Player"), json!(999_999)])).await,
            Outcome::Result(json!(true))
        );
        assert_eq!(
            admin.call(&mod_a, &req("adminDisconnectUser", vec![json!(""), json!(player_sid), json!("bye")])).await,
            Outcome::Result(json!(true))
        );
        assert_eq!(
            admin.call(&admin_a, &req("adminLockUser", vec![json!(""), json!("Player"), json!(999_999)])).await,
            Outcome::Result(json!(true))
        );
        assert_eq!(
            admin.call(&admin_a, &req("adminActivateUser", vec![json!(""), json!("Player"), json!(false)])).await,
            Outcome::Result(json!(true))
        );
        assert_eq!(
            admin.call(&admin_a, &req("adminToggleActivateUser", vec![json!(""), json!("Player")])).await,
            Outcome::Result(json!(true))
        );

        let Outcome::Result(audit) = sessions.call(&owner, &req("adminAudit", vec![])).await else {
            panic!("expected audit list");
        };
        let actions: Vec<&str> = audit.as_array().unwrap().iter().filter_map(|e| e["action"].as_str()).collect();
        for expected in ["user.mute", "user.disconnect", "user.lock", "user.deactivate", "user.activate"] {
            assert!(actions.contains(&expected), "missing audit action {expected} in {actions:?}");
        }
    }

    #[tokio::test]
    async fn image_warm_rpcs_require_admin_and_save_schedule() {
        let cfg = ServerConfig { accounts: true, owner: "Owner".into(), ..ServerConfig::default() };
        let sessions = SessionManager::in_memory(cfg).await.unwrap();
        let events = EventManager::new();
        let lobby = LobbyManager::in_memory(sessions.clone(), events).await.unwrap();
        let admin = AdminLiveManager::new(sessions.clone(), lobby);

        let (tx_mod, _rx_mod) = tokio::sync::mpsc::unbounded_channel();
        let (tx_own, _rx_own) = tokio::sync::mpsc::unbounded_channel();
        sessions.register_connection(1, "127.0.0.1", tx_own);
        sessions.register_connection(2, "127.0.0.2", tx_mod);
        let own = owner_caller();
        for (u, e) in [("Owner", "owner@example.com"), ("ModUser", "mod@example.com")] {
            assert_eq!(
                sessions
                    .call(&own, &req("authRegister", vec![json!(""), json!(u), json!("password123"), json!(e)]))
                    .await,
                Outcome::Result(json!(true))
            );
        }
        assert!(matches!(
            sessions
                .call(&own, &req("adminStaffGrant", vec![json!("ModUser"), json!("moderator"), json!("test")]))
                .await,
            Outcome::Result(_)
        ));
        let mod_caller = Caller {
            user: Some("ModUser".into()),
            account: true,
            connection: 2,
            ip: "127.0.0.2".into(),
            ..Caller::default()
        };

        // Moderator cannot access image warmer controls.
        assert!(matches!(admin.call(&mod_caller, &req("adminImageWarmStatus", vec![])).await, Outcome::Error { .. }));
        assert!(matches!(
            admin.call(&mod_caller, &req("adminImageWarmSchedule", vec![json!(true)])).await,
            Outcome::Error { .. }
        ));

        let Outcome::Result(status) = admin.call(&own, &req("adminImageWarmStatus", vec![])).await else {
            panic!("expected status");
        };
        assert!(status.get("available").is_some());
        let Outcome::Result(sched) = admin
            .call(&own, &req("adminImageWarmSchedule", vec![json!(true), json!("all"), json!(["normal"]), json!(3.5)]))
            .await
        else {
            panic!("expected schedule result");
        };
        assert_eq!(sched["nightly"], true);
        assert_eq!(sched["scope"], "all");
        assert_eq!(sched["rate"], 3.5);
    }
}
