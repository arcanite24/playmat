//! Stage 3A: Session hub, authentication (Shiro SHA-256 compatible), account lifecycle,
//! staff management, access policy, runtime settings, maintenance mode, deck sharing,
//! player reports, client error reports, support status/looks, and payment webhooks.

use playmat_protocol::handlers::Caller;
use playmat_protocol::jsonrpc::{Outcome, Request, INTERNAL_ERROR, INVALID_PARAMS, METHOD_NOT_FOUND, NOT_AUTHORIZED};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use sqlx::sqlite::{SqliteConnectOptions, SqlitePool, SqlitePoolOptions};
use sqlx::Row;
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::sync::mpsc;
use tracing::{info, warn};

/// Rate limit JSON-RPC error code matching Java's `RpcException.RATE_LIMITED`.
pub const RATE_LIMITED: i64 = -32003;

const SHIRO_ITERATIONS: i32 = 1024;
const REMEMBERED_TTL_MS: i64 = 90 * 24 * 60 * 60 * 1000;
const RESTORE_TTL_MS: i64 = 24 * 60 * 60 * 1000;
const CODE_TTL_MS: i64 = 30 * 60 * 1000;
const MAX_CODE_TRIES: u32 = 5;
const MAX_SHARED_DECKS: i64 = 20;
const MAX_OPEN_REPORTS_PER_REPORTER: i64 = 10;
const MAX_LOOKS: usize = 16;
const FEEDBACK_PER_HOUR: usize = 5;
const REGISTER_PER_HOUR: usize = 5;
const DELETE_TRIES_PER_HOUR: usize = 5;
pub const MAX_MAINTENANCE_MINUTES: i64 = 24 * 60;
const MAX_NOTICE_CHARS: usize = 300;
const DEFAULT_SUPPORT_GOAL_CENTS: i64 = 4000;
const DEFAULT_SUPPORT_COSTS: &str = "Server hosting, domain, and backups";

/// All RPC methods handled by `SessionManager` (77 methods across Session, Account,
/// MyAccount, Access, Staff, Accounts, Settings, Support).
pub const METHODS: &[&str] = &[
    // Session (16)
    "ping",
    "setCapabilities",
    "connectUser",
    "connectAdmin",
    "sessionGetRestoreToken",
    "sessionUserName",
    "authRememberLogin",
    "authForgetLogin",
    "authRegister",
    "authSendTokenToEmail",
    "authResetPassword",
    "disconnectSession",
    "playerLogout",
    "oidcLogout",
    "connectSetUserData",
    "sendFeedback",
    // Account (6 beyond decks.rs; decks.rs handles deckSync*)
    "serverInfo",
    "deckShareSet",
    "deckSharedList",
    "deckSharedGet",
    "reportPlayer",
    "clientReportError",
    // MyAccount (5)
    "accountEmailStatus",
    "accountEmailVerifyStart",
    "accountEmailVerify",
    "accountExport",
    "accountDelete",
    // Access (17)
    "adminAudit",
    "adminAccess",
    "adminAccessPreview",
    "adminSetAccessMode",
    "adminAllowAdd",
    "adminAllowRemovePreview",
    "adminAllowRemove",
    "adminInviteCreate",
    "adminInviteRevoke",
    "adminAccessDecide",
    "adminSetNotice",
    "inviteCheck",
    "githubStart",
    "githubFinish",
    "oidcStart",
    "oidcFinish",
    "accessRequest",
    // Staff (4)
    "staffMe",
    "adminStaff",
    "adminStaffGrant",
    "adminStaffRevoke",
    // Accounts (9)
    "adminAccounts",
    "adminAccount",
    "adminResetCode",
    "adminAccountExport",
    "adminDeleteAccount",
    "adminCareer",
    "adminCareerRevoke",
    "adminFeedback",
    "adminFeedbackMark",
    // Settings (5)
    "adminSettings",
    "adminSetSetting",
    "adminMaintenance",
    "adminMaintenanceCancel",
    "adminDiscordTest",
    // Support (3 beyond support.rs, plus fallback for the rest)
    "supportStatus",
    "profileSetLook",
    "profileLooks",
];

/// Push notification delivered to a live WebSocket connection.
#[derive(Debug, Clone)]
pub enum PushEvent {
    Event(Value),
    Close { code: u16, reason: String },
}

/// Server configuration read from environment variables.
#[derive(Debug, Clone)]
pub struct ServerConfig {
    pub accounts: bool,
    pub admin_password: String,
    pub owner: String,
    pub server_name: String,
    pub test_mode: bool,
    pub min_user_name_length: i64,
    pub max_user_name_length: i64,
    pub min_password_length: i64,
    pub max_password_length: i64,
    pub contact_email: Option<String>,
    pub turnstile_site_key: Option<String>,
    pub turnstile_secret: Option<String>,
    pub github_client_id: Option<String>,
    pub github_client_secret: Option<String>,
    pub github_repo: String,
    pub oidc_issuer: Option<String>,
    pub oidc_client_id: Option<String>,
    pub oidc_client_secret: Option<String>,
    pub oidc_name: String,
    pub oidc_only: bool,
    pub trusted_header: Option<String>,
    pub passwords_off: bool,
    pub discord_lobby_webhook: Option<String>,
    pub discord_staff_webhook: Option<String>,
    pub kofi_token: String,
    pub github_sponsors_secret: String,
    pub rust_engine_opt_in: bool,
    pub career_env_off: bool,
    pub public_url: String,
    pub mail_configured: bool,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            accounts: false,
            admin_password: String::new(),
            owner: String::new(),
            server_name: "Playmat".into(),
            test_mode: false,
            min_user_name_length: 3,
            max_user_name_length: 14,
            min_password_length: 8,
            max_password_length: 100,
            contact_email: None,
            turnstile_site_key: None,
            turnstile_secret: None,
            github_client_id: None,
            github_client_secret: None,
            github_repo: String::new(),
            oidc_issuer: None,
            oidc_client_id: None,
            oidc_client_secret: None,
            oidc_name: "OIDC".into(),
            oidc_only: false,
            trusted_header: None,
            passwords_off: false,
            discord_lobby_webhook: None,
            discord_staff_webhook: None,
            kofi_token: String::new(),
            github_sponsors_secret: String::new(),
            rust_engine_opt_in: true,
            career_env_off: false,
            public_url: "http://localhost:5173".into(),
            mail_configured: false,
        }
    }
}

impl ServerConfig {
    pub fn from_env() -> Self {
        let env = |k: &str| std::env::var(k).ok().map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
        let env_bool = |k: &str, default: bool| {
            env(k).map(|v| matches!(v.to_ascii_lowercase().as_str(), "true" | "1" | "on" | "yes")).unwrap_or(default)
        };
        let career_env_off =
            env("XMAGE_CAREER").is_some_and(|v| matches!(v.to_ascii_lowercase().as_str(), "off" | "false" | "0"));
        let mail_configured = env("XMAGE_MAIL_SMTP_HOST").or_else(|| env("XMAGE_MAIL_HOST")).is_some()
            || env("XMAGE_MAILGUN_API_KEY").is_some();
        let passwords_off = env("XMAGE_PASSWORD_SIGNIN")
            .map(|v| matches!(v.to_ascii_lowercase().as_str(), "false" | "0" | "no" | "off"))
            .unwrap_or_else(|| env_bool("XMAGE_PASSWORDS_OFF", false));
        Self {
            accounts: env_bool("XMAGE_AUTH", false),
            admin_password: env("XMAGE_ADMIN_PASSWORD").unwrap_or_default(),
            owner: env("XMAGE_OWNER").unwrap_or_default(),
            server_name: env("XMAGE_SERVER_NAME").unwrap_or_else(|| "Playmat".into()),
            test_mode: env_bool("XMAGE_TEST_MODE", false),
            min_user_name_length: 3,
            max_user_name_length: 14,
            min_password_length: 8,
            max_password_length: 100,
            contact_email: env("XMAGE_CONTACT_EMAIL"),
            turnstile_site_key: env("XMAGE_TURNSTILE_SITE_KEY"),
            turnstile_secret: env("XMAGE_TURNSTILE_SECRET"),
            github_client_id: env("XMAGE_GITHUB_CLIENT_ID"),
            github_client_secret: env("XMAGE_GITHUB_CLIENT_SECRET"),
            github_repo: env("XMAGE_GITHUB_REPO").unwrap_or_default(),
            oidc_issuer: env("XMAGE_OIDC_DISCOVERY").or_else(|| env("XMAGE_OIDC_ISSUER")),
            oidc_client_id: env("XMAGE_OIDC_CLIENT_ID"),
            oidc_client_secret: env("XMAGE_OIDC_CLIENT_SECRET"),
            oidc_name: env("XMAGE_OIDC_LABEL").or_else(|| env("XMAGE_OIDC_NAME")).unwrap_or_else(|| "OIDC".into()),
            oidc_only: env_bool("XMAGE_OIDC_ONLY", false),
            trusted_header: env("XMAGE_AUTH_TRUSTED_HEADER").or_else(|| env("XMAGE_TRUSTED_HEADER")),
            passwords_off,
            discord_lobby_webhook: env("XMAGE_DISCORD_WEBHOOK"),
            discord_staff_webhook: env("XMAGE_DISCORD_STAFF_WEBHOOK"),
            kofi_token: env("XMAGE_KOFI_TOKEN").unwrap_or_default(),
            github_sponsors_secret: env("XMAGE_GITHUB_SPONSORS_SECRET").unwrap_or_default(),
            rust_engine_opt_in: env_bool("XMAGE_RUST_OPT_IN", true),
            career_env_off,
            public_url: env("XMAGE_PUBLIC_URL").unwrap_or_else(|| "http://localhost:5173".into()),
            mail_configured,
        }
    }
}

#[derive(Debug, Clone)]
pub struct MaintenancePlan {
    pub starts_at: i64,
    pub message: String,
    pub restart_when_idle: bool,
    pub announced_by: String,
    pub announced_at: i64,
}

impl MaintenancePlan {
    pub fn to_json(&self) -> Value {
        json!({
            "startsAt": self.starts_at,
            "message": self.message,
            "restartWhenIdle": self.restart_when_idle,
            "announcedBy": self.announced_by,
            "announcedAt": self.announced_at,
        })
    }
}

#[derive(Debug, Clone)]
pub struct OnlineSessionInfo {
    pub session_id: String,
    pub user_name: String,
    pub admin: bool,
    pub account: bool,
    pub connection_id: u64,
    pub ip: String,
    pub connected_at: i64,
    pub last_activity: i64,
    pub state: String,
    pub playing: String,
    pub user_data: Value,
    pub capabilities: Vec<String>,
}

struct ActiveSession {
    info: OnlineSessionInfo,
    restore_token: String,
    oidc_token: Option<String>,
    oidc_exp: i64,
}

#[derive(Clone)]
struct ConnectionEntry {
    tx: mpsc::UnboundedSender<PushEvent>,
    capabilities: Vec<String>,
}

struct ThrottleEntry {
    failures: u32,
    locked_until: i64,
}

struct CodeEntry {
    code: String,
    email: String,
    expires_at: i64,
    tries: u32,
}

struct OAuthState {
    provider: String,
    created_at: i64,
    verified_id: Option<String>,
    verified_login: Option<String>,
    verified_email: Option<String>,
}

#[derive(Default)]
struct LiveState {
    connections: HashMap<u64, ConnectionEntry>,
    sessions: HashMap<String, ActiveSession>,
    by_user: HashMap<String, String>,
    by_connection: HashMap<u64, String>,
    restore_tokens: HashMap<String, (String, i64)>,
    throttle: HashMap<String, ThrottleEntry>,
    rate_slots: HashMap<String, Vec<i64>>,
    email_codes: HashMap<String, CodeEntry>,
    reset_codes: HashMap<String, CodeEntry>,
    oauth_states: HashMap<String, OAuthState>,
    maintenance: Option<MaintenancePlan>,
    user_data: HashMap<String, Value>,
    access_mode: Option<String>,
    notice: Option<String>,
    muted_memory: HashMap<String, i64>,
    locked_memory: HashMap<String, i64>,
}

/// Process-wide session, auth, access, account, settings, and webhook manager.
pub struct SessionManager {
    pub config: ServerConfig,
    accounts: SqlitePool,
    admin: SqlitePool,
    reports: SqlitePool,
    decks: SqlitePool,
    support: SqlitePool,
    career: std::sync::RwLock<Option<SqlitePool>>,
    live: Mutex<LiveState>,
}

const ACCOUNTS_SCHEMA: &[&str] = &[
    "CREATE TABLE IF NOT EXISTS authorized_user (name VARCHAR COLLATE NOCASE PRIMARY KEY, password VARCHAR, \
     salt VARCHAR, hashAlgorithm VARCHAR, hashIterations INTEGER, email VARCHAR COLLATE NOCASE UNIQUE, \
     active BOOLEAN, lockedUntil VARCHAR, chatLockedUntil VARCHAR, lastConnection VARCHAR)",
    "CREATE TABLE IF NOT EXISTS remembered_login (tokenHash VARCHAR PRIMARY KEY, name VARCHAR COLLATE NOCASE, lastUsed BIGINT)",
    "CREATE INDEX IF NOT EXISTS remembered_login_name_index ON remembered_login (name)",
    "CREATE TABLE IF NOT EXISTS email_verified (name VARCHAR COLLATE NOCASE PRIMARY KEY, email VARCHAR COLLATE NOCASE, verifiedAt BIGINT)",
];

const ADMIN_SCHEMA: &[&str] = &[
    "CREATE TABLE IF NOT EXISTS `audit_entry` (`id` INTEGER PRIMARY KEY AUTOINCREMENT, `at` BIGINT, `actor` VARCHAR, \
     `action` VARCHAR, `target` VARCHAR, `detail` VARCHAR, `reason` VARCHAR)",
    "CREATE TABLE IF NOT EXISTS `allow_entry` (`id` INTEGER PRIMARY KEY AUTOINCREMENT, `name` VARCHAR, `email` VARCHAR, \
     `note` VARCHAR, `addedBy` VARCHAR, `addedAt` BIGINT)",
    "CREATE TABLE IF NOT EXISTS `invite` (`code` VARCHAR PRIMARY KEY, `note` VARCHAR, `createdBy` VARCHAR, \
     `createdAt` BIGINT, `expiresAt` BIGINT, `maxUses` INTEGER, `uses` INTEGER, `revoked` BOOLEAN, `usedBy` VARCHAR)",
    "CREATE TABLE IF NOT EXISTS `admin_staff` (`key` VARCHAR PRIMARY KEY, `name` VARCHAR, `role` VARCHAR, \
     `grantedBy` VARCHAR, `grantedAt` BIGINT)",
    "CREATE TABLE IF NOT EXISTS `admin_setting` (`name` VARCHAR PRIMARY KEY, `value` VARCHAR, `changedBy` VARCHAR, `changedAt` BIGINT)",
    "CREATE TABLE IF NOT EXISTS `access_request` (`id` INTEGER PRIMARY KEY AUTOINCREMENT, `name` VARCHAR, `email` VARCHAR, \
     `note` VARCHAR, `createdAt` BIGINT, `status` VARCHAR, `decidedBy` VARCHAR, `decidedAt` BIGINT)",
    "CREATE TABLE IF NOT EXISTS `github_link` (`githubId` BIGINT PRIMARY KEY, `login` VARCHAR, `account` VARCHAR, `linkedAt` BIGINT)",
    "CREATE TABLE IF NOT EXISTS `oidc_link` (`sub` VARCHAR PRIMARY KEY, `displayName` VARCHAR, `email` VARCHAR, \
     `account` VARCHAR, `linkedAt` BIGINT, `lastToken` VARCHAR, `lastTokenExp` BIGINT)",
    "CREATE TABLE IF NOT EXISTS `admin_feedback` (`id` INTEGER PRIMARY KEY AUTOINCREMENT, `createdAt` BIGINT, \
     `userName` VARCHAR, `type` VARCHAR, `title` VARCHAR, `message` VARCHAR, `context` VARCHAR, `status` VARCHAR, \
     `note` VARCHAR, `handledBy` VARCHAR, `handledAt` BIGINT)",
    "CREATE TABLE IF NOT EXISTS `admin_client_error` (`id` INTEGER PRIMARY KEY AUTOINCREMENT, `fingerprint` VARCHAR UNIQUE, \
     `message` VARCHAR, `source` VARCHAR, `path` VARCHAR, `stack` VARCHAR, `appVersion` VARCHAR, `userAgent` VARCHAR, \
     `context` VARCHAR, `lastUser` VARCHAR, `count` INTEGER, `firstSeen` BIGINT, `lastSeen` BIGINT, `resolved` BOOLEAN, \
     `resolvedBy` VARCHAR, `resolvedAt` BIGINT, `regressed` BOOLEAN)",
];

const REPORTS_SCHEMA: &[&str] =
    &["CREATE TABLE IF NOT EXISTS `player_report` (`id` INTEGER PRIMARY KEY AUTOINCREMENT, `reporter` VARCHAR, \
     `reported` VARCHAR, `reason` VARCHAR, `details` VARCHAR, `gameId` VARCHAR, `createdAt` BIGINT, `open` BOOLEAN, \
     `resolution` VARCHAR, `closedAt` BIGINT)"];

const DECKS_SCHEMA: &[&str] = &[
    "CREATE TABLE IF NOT EXISTS `web_deck` (`key` VARCHAR PRIMARY KEY, `owner` VARCHAR, `deckId` VARCHAR, \
     `name` VARCHAR, `updatedAt` BIGINT, `deleted` BOOLEAN, `data` TEXT)",
    "CREATE TABLE IF NOT EXISTS `web_deck_share` (`key` VARCHAR PRIMARY KEY, `owner` VARCHAR, `ownerName` VARCHAR, \
     `deckId` VARCHAR, `sharedAt` BIGINT)",
];

const SUPPORT_SCHEMA: &[&str] = &[
    "CREATE TABLE IF NOT EXISTS meta (key TEXT PRIMARY KEY, value TEXT NOT NULL)",
    "CREATE TABLE IF NOT EXISTS payments (id INTEGER PRIMARY KEY AUTOINCREMENT, provider TEXT NOT NULL, \
     provider_id TEXT NOT NULL, kind TEXT NOT NULL, amount_cents INTEGER NOT NULL, currency TEXT NOT NULL, \
     tier TEXT, from_name TEXT, message TEXT, is_public INTEGER NOT NULL DEFAULT 0, account TEXT COLLATE NOCASE, \
     linked_by TEXT, received_at INTEGER NOT NULL, revoked INTEGER NOT NULL DEFAULT 0, revoked_reason TEXT, \
     sponsor_id INTEGER, UNIQUE(provider, provider_id))",
    "CREATE TABLE IF NOT EXISTS codes (account TEXT PRIMARY KEY COLLATE NOCASE, code TEXT NOT NULL UNIQUE, created_at INTEGER NOT NULL)",
    "CREATE TABLE IF NOT EXISTS perks (account TEXT NOT NULL COLLATE NOCASE, kind TEXT NOT NULL, item TEXT NOT NULL, \
     source TEXT NOT NULL, granted_at INTEGER NOT NULL, PRIMARY KEY(account, kind, item))",
    "CREATE TABLE IF NOT EXISTS notices (account TEXT PRIMARY KEY COLLATE NOCASE, payment_id INTEGER, at INTEGER NOT NULL)",
    "CREATE TABLE IF NOT EXISTS sponsorships (github_id INTEGER PRIMARY KEY, login TEXT, node_id TEXT, \
     monthly_cents INTEGER NOT NULL, active INTEGER NOT NULL DEFAULT 1, account TEXT COLLATE NOCASE, \
     started_at INTEGER NOT NULL, updated_at INTEGER NOT NULL)",
    "CREATE TABLE IF NOT EXISTS looks (account TEXT PRIMARY KEY COLLATE NOCASE, sleeve TEXT, cloth TEXT, avatar TEXT, \
     frame TEXT, title TEXT, flair TEXT, pet TEXT, updated_at INTEGER NOT NULL DEFAULT 0)",
    "CREATE TABLE IF NOT EXISTS prefs (account TEXT PRIMARY KEY COLLATE NOCASE, wall INTEGER NOT NULL DEFAULT 0)",
];

async fn open_sqlite(path: &Path, schema: &[&str]) -> anyhow::Result<SqlitePool> {
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir)?;
    }
    let opts = SqliteConnectOptions::new().filename(path).create_if_missing(true).busy_timeout(Duration::from_secs(10));
    let pool = SqlitePoolOptions::new().max_connections(2).connect_with(opts).await?;
    for stmt in schema {
        sqlx::query(stmt).execute(&pool).await?;
    }
    Ok(pool)
}

async fn open_memory(schema: &[&str]) -> anyhow::Result<SqlitePool> {
    let opts = SqliteConnectOptions::new().in_memory(true).shared_cache(false);
    let pool = SqlitePoolOptions::new().max_connections(1).connect_with(opts).await?;
    for stmt in schema {
        sqlx::query(stmt).execute(&pool).await?;
    }
    Ok(pool)
}

impl SessionManager {
    pub async fn open_dir(db_dir: &Path, config: ServerConfig) -> anyhow::Result<Arc<Self>> {
        let accounts = open_sqlite(&db_dir.join("authorized_user.db"), ACCOUNTS_SCHEMA).await?;
        let admin = open_sqlite(&db_dir.join("web_admin.db"), ADMIN_SCHEMA).await?;
        let reports = open_sqlite(&db_dir.join("web_reports.db"), REPORTS_SCHEMA).await?;
        let decks = open_sqlite(&db_dir.join("web_decks.db"), DECKS_SCHEMA).await?;
        let support = open_sqlite(&db_dir.join("support.db"), SUPPORT_SCHEMA).await?;
        let career_path = db_dir.join("career.db");
        let career = if career_path.is_file() {
            SqlitePoolOptions::new()
                .max_connections(1)
                .connect_with(SqliteConnectOptions::new().filename(&career_path).busy_timeout(Duration::from_secs(10)))
                .await
                .ok()
        } else {
            None
        };
        Ok(Arc::new(Self {
            config,
            accounts,
            admin,
            reports,
            decks,
            support,
            career: std::sync::RwLock::new(career),
            live: Mutex::new(LiveState::default()),
        }))
    }

    pub async fn in_memory(config: ServerConfig) -> anyhow::Result<Arc<Self>> {
        Ok(Arc::new(Self {
            config,
            accounts: open_memory(ACCOUNTS_SCHEMA).await?,
            admin: open_memory(ADMIN_SCHEMA).await?,
            reports: open_memory(REPORTS_SCHEMA).await?,
            decks: open_memory(DECKS_SCHEMA).await?,
            support: open_memory(SUPPORT_SCHEMA).await?,
            career: std::sync::RwLock::new(None),
            live: Mutex::new(LiveState::default()),
        }))
    }

    /// Creates a `SessionManager` using environment variables (`XMAGE_PLATFORM_DB_DIR` or
    /// inferred from `XMAGE_PLATFORM_ADMIN` / `XMAGE_PLATFORM_ACCOUNTS` / `XMAGE_PLATFORM_DECKS`).
    pub async fn from_env() -> Arc<Self> {
        let config = ServerConfig::from_env();
        let dir = std::env::var("XMAGE_PLATFORM_DB_DIR")
            .ok()
            .filter(|v| !v.trim().is_empty())
            .map(std::path::PathBuf::from)
            .or_else(|| {
                for k in ["XMAGE_PLATFORM_ADMIN", "XMAGE_PLATFORM_ACCOUNTS", "XMAGE_PLATFORM_DECKS"] {
                    if let Ok(v) = std::env::var(k) {
                        if !v.trim().is_empty() {
                            if let Some(p) = Path::new(v.trim()).parent() {
                                if !p.as_os_str().is_empty() {
                                    return Some(p.to_path_buf());
                                }
                            }
                        }
                    }
                }
                None
            });
        if let Some(dir) = dir {
            match Self::open_dir(&dir, config.clone()).await {
                Ok(mgr) => {
                    info!("SessionManager opened SQLite stores in {}", dir.display());
                    return mgr;
                }
                Err(e) => warn!("SessionManager failed to open {}: {e}; using in-memory", dir.display()),
            }
        }
        Self::in_memory(config).await.expect("in-memory sqlite")
    }

    pub fn set_career(&self, pool: SqlitePool) {
        *self.career.write().unwrap() = Some(pool);
    }

    fn career_pool(&self) -> Option<SqlitePool> {
        self.career.read().unwrap().clone()
    }

    pub fn handles(&self, method: &str) -> bool {
        METHODS.contains(&method)
    }

    pub fn accounts_enabled(&self) -> bool {
        self.config.accounts
    }

    // -------------------------------------------------------------------------
    // Live connection registry & push hub
    // -------------------------------------------------------------------------

    pub fn register_connection(&self, conn_id: u64, _ip: &str, tx: mpsc::UnboundedSender<PushEvent>) {
        let mut live = self.live.lock().unwrap();
        live.connections.insert(conn_id, ConnectionEntry { tx, capabilities: Vec::new() });
    }

    pub fn unregister_connection(&self, conn_id: u64) {
        let mut live = self.live.lock().unwrap();
        live.connections.remove(&conn_id);
        if let Some(sid) = live.by_connection.remove(&conn_id) {
            if let Some(sess) = live.sessions.remove(&sid) {
                let key = sess.info.user_name.to_lowercase();
                if live.by_user.get(&key).map(String::as_str) == Some(sid.as_str()) {
                    live.by_user.remove(&key);
                }
            }
        }
    }

    pub fn caller_for_connection(&self, conn_id: u64) -> Option<(Option<String>, bool, bool, Option<String>)> {
        let live = self.live.lock().unwrap();
        let sid = live.by_connection.get(&conn_id)?;
        let sess = live.sessions.get(sid)?;
        Some((
            Some(sess.info.user_name.clone()),
            sess.info.admin,
            sess.info.account,
            Some(sess.info.session_id.clone()),
        ))
    }

    pub fn push_to_connection(&self, conn_id: u64, event: Value) -> bool {
        let live = self.live.lock().unwrap();
        live.connections.get(&conn_id).is_some_and(|c| c.tx.send(PushEvent::Event(event)).is_ok())
    }

    pub fn push_to_user(&self, user: &str, event: Value) -> bool {
        let live = self.live.lock().unwrap();
        let Some(sid) = live.by_user.get(&user.to_lowercase()) else {
            return false;
        };
        let Some(sess) = live.sessions.get(sid) else {
            return false;
        };
        live.connections.get(&sess.info.connection_id).is_some_and(|c| c.tx.send(PushEvent::Event(event)).is_ok())
    }

    pub fn broadcast(&self, event: Value) {
        let live = self.live.lock().unwrap();
        for conn in live.connections.values() {
            let _ = conn.tx.send(PushEvent::Event(event.clone()));
        }
    }

    pub fn evict_user(&self, user: &str, code: u16, reason: &str) -> bool {
        let mut live = self.live.lock().unwrap();
        let key = user.to_lowercase();
        let Some(sid) = live.by_user.remove(&key) else {
            return false;
        };
        if let Some(sess) = live.sessions.remove(&sid) {
            live.by_connection.remove(&sess.info.connection_id);
            if let Some(conn) = live.connections.get(&sess.info.connection_id) {
                let _ = conn.tx.send(PushEvent::Close { code, reason: reason.to_string() });
            }
            return true;
        }
        false
    }

    pub fn end_session_by_id(&self, session_id: &str, reason: &str) -> bool {
        let mut live = self.live.lock().unwrap();
        let Some(sess) = live.sessions.remove(session_id) else {
            return false;
        };
        live.by_connection.remove(&sess.info.connection_id);
        let key = sess.info.user_name.to_lowercase();
        if live.by_user.get(&key).map(String::as_str) == Some(session_id) {
            live.by_user.remove(&key);
        }
        if let Some(conn) = live.connections.get(&sess.info.connection_id) {
            let _ = conn.tx.send(PushEvent::Close { code: 4000, reason: reason.to_string() });
        }
        true
    }

    pub fn online_sessions(&self) -> Vec<OnlineSessionInfo> {
        let live = self.live.lock().unwrap();
        live.sessions.values().map(|s| s.info.clone()).collect()
    }

    pub fn is_online(&self, user: &str) -> bool {
        let live = self.live.lock().unwrap();
        live.by_user.contains_key(&user.to_lowercase())
    }

    pub fn is_muted(&self, user: &str) -> bool {
        let now = now_ms();
        let live = self.live.lock().unwrap();
        live.muted_memory.get(&user.to_lowercase()).is_some_and(|&until| until > now)
    }

    pub async fn set_muted(&self, user: &str, minutes: i64) -> bool {
        let until = if minutes > 0 { now_ms() + minutes * 60_000 } else { 0 };
        self.live.lock().unwrap().muted_memory.insert(user.to_lowercase(), until);
        let ts = if until > 0 { Some(format_date(until)) } else { None };
        let _ = sqlx::query("UPDATE authorized_user SET chatLockedUntil = ? WHERE name = ?")
            .bind(ts)
            .bind(user)
            .execute(&self.accounts)
            .await;
        true
    }

    pub async fn set_locked(&self, user: &str, minutes: i64) -> bool {
        let until = if minutes > 0 { now_ms() + minutes * 60_000 } else { 0 };
        self.live.lock().unwrap().locked_memory.insert(user.to_lowercase(), until);
        let ts = if until > 0 { Some(format_date(until)) } else { None };
        let _ = sqlx::query("UPDATE authorized_user SET lockedUntil = ? WHERE name = ?")
            .bind(ts)
            .bind(user)
            .execute(&self.accounts)
            .await;
        if until > now_ms() {
            self.evict_user(user, 4000, "Account locked by staff");
        }
        true
    }

    pub async fn set_active(&self, user: &str, active: bool) -> bool {
        let updated = sqlx::query("UPDATE authorized_user SET active = ? WHERE name = ?")
            .bind(active)
            .bind(user)
            .execute(&self.accounts)
            .await
            .map(|r| r.rows_affected() > 0)
            .unwrap_or(false);
        if !active {
            self.evict_user(user, 4000, "Account deactivated by staff");
        }
        updated
    }

    pub async fn toggle_active(&self, user: &str) -> bool {
        let cur: Option<bool> = sqlx::query_scalar("SELECT active FROM authorized_user WHERE name = ?")
            .bind(user)
            .fetch_optional(&self.accounts)
            .await
            .ok()
            .flatten();
        if let Some(active) = cur {
            self.set_active(user, !active).await;
            !active
        } else {
            false
        }
    }

    pub fn set_user_playing(&self, user: &str, state: &str, playing: &str) {
        let mut live = self.live.lock().unwrap();
        if let Some(sid) = live.by_user.get(&user.to_lowercase()).cloned() {
            if let Some(sess) = live.sessions.get_mut(&sid) {
                sess.info.state = state.to_string();
                sess.info.playing = playing.to_string();
                sess.info.last_activity = now_ms();
            }
        }
    }

    pub fn user_data_of(&self, user: &str) -> Value {
        let live = self.live.lock().unwrap();
        live.user_data.get(&user.to_lowercase()).cloned().unwrap_or_else(|| json!({}))
    }

    pub fn maintenance_plan(&self) -> Option<MaintenancePlan> {
        self.live.lock().unwrap().maintenance.clone()
    }

    pub fn maintenance_json(&self) -> Value {
        match self.maintenance_plan() {
            Some(plan) => json!({
                "active": true,
                "maintenanceAt": plan.starts_at,
                "startsAt": plan.starts_at,
                "message": plan.message,
                "restartWhenIdle": plan.restart_when_idle,
                "announcedBy": plan.announced_by,
                "announcedAt": plan.announced_at,
            }),
            None => json!({"active": false}),
        }
    }

    /// Schedules server maintenance, records an audit entry, and broadcasts a notice.
    pub async fn start_maintenance(
        &self,
        minutes: i64,
        message: &str,
        restart_when_idle: bool,
        actor: &str,
    ) -> Result<MaintenancePlan, String> {
        if !(0..=MAX_MAINTENANCE_MINUTES).contains(&minutes) {
            return Err(format!("Maintenance starts within 0 to {MAX_MAINTENANCE_MINUTES} minutes"));
        }
        let message = message.trim().to_string();
        if message.chars().count() > 300 {
            return Err("The message is 300 characters at most".to_string());
        }
        let now = now_ms();
        let plan = MaintenancePlan {
            starts_at: now + minutes * 60_000,
            message: message.clone(),
            restart_when_idle,
            announced_by: actor.to_string(),
            announced_at: now,
        };
        self.live.lock().unwrap().maintenance = Some(plan.clone());
        let detail = format!("in {minutes} min{}", if restart_when_idle { ", restart when idle" } else { "" });
        self.record_audit(actor, "maintenance.announce", None, Some(&detail), Some(&message)).await;
        self.broadcast(json!({
            "method": "SERVER_MESSAGE",
            "data": format!("Server maintenance scheduled in {minutes} minutes. {message}"),
        }));
        Ok(plan)
    }

    /// Cancels any planned maintenance and returns whether maintenance had been active.
    pub async fn cancel_maintenance(&self, actor: &str) -> bool {
        let had = self.live.lock().unwrap().maintenance.take().is_some();
        if had {
            self.record_audit(actor, "maintenance.cancel", None, None, None).await;
            self.broadcast(json!({
                "method": "SERVER_MESSAGE",
                "data": "Planned maintenance has been cancelled.",
            }));
        }
        had
    }

    pub fn is_maintenance_active(&self) -> bool {
        self.live.lock().unwrap().maintenance.is_some()
    }

    pub async fn staff_role_of(&self, caller: &Caller) -> Option<(&'static str, String)> {
        if caller.admin {
            return Some(("owner", "Admin".to_string()));
        }
        let user = caller.user.as_deref()?;
        if !self.config.owner.is_empty() && user.eq_ignore_ascii_case(&self.config.owner) {
            return Some(("owner", user.to_string()));
        }
        if !caller.account && !self.config.accounts {
            return None;
        }
        let role: Option<String> = sqlx::query_scalar("SELECT `role` FROM `admin_staff` WHERE `key` = ?")
            .bind(user.to_lowercase())
            .fetch_optional(&self.admin)
            .await
            .ok()
            .flatten();
        match role.as_deref() {
            Some("owner") => Some(("owner", user.to_string())),
            Some("admin") => Some(("admin", user.to_string())),
            Some("moderator") => Some(("moderator", user.to_string())),
            _ => None,
        }
    }

    pub async fn require_staff(&self, caller: &Caller, min_rank: u8) -> Result<String, Outcome> {
        let Some((role, actor)) = self.staff_role_of(caller).await else {
            return Err(Outcome::error(NOT_AUTHORIZED, "Staff only"));
        };
        let rank = match role {
            "owner" => 3,
            "admin" => 2,
            "moderator" => 1,
            _ => 0,
        };
        if rank < min_rank {
            return Err(Outcome::error(NOT_AUTHORIZED, "Insufficient staff role"));
        }
        Ok(actor)
    }

    async fn record_audit(
        &self,
        actor: &str,
        action: &str,
        target: Option<&str>,
        detail: Option<&str>,
        reason: Option<&str>,
    ) {
        let _ = sqlx::query(
            "INSERT INTO `audit_entry` (`at`, `actor`, `action`, `target`, `detail`, `reason`) \
             VALUES (?, ?, ?, ?, ?, ?)",
        )
        .bind(now_ms())
        .bind(actor)
        .bind(action)
        .bind(target)
        .bind(detail)
        .bind(reason)
        .execute(&self.admin)
        .await;
    }

    // -------------------------------------------------------------------------
    // RPC Entry Point
    // -------------------------------------------------------------------------

    pub async fn call(&self, caller: &Caller, request: &Request) -> Outcome {
        let p = &request.params;
        match request.method.as_str() {
            // --- Session (16) ---
            "ping" => self.rpc_ping(caller, p),
            "setCapabilities" => self.rpc_set_capabilities(caller, p),
            "connectUser" => self.rpc_connect_user(caller, p).await,
            "connectAdmin" => self.rpc_connect_admin(caller, p),
            "sessionGetRestoreToken" => self.rpc_session_get_restore_token(caller, p),
            "sessionUserName" => self.rpc_session_user_name(caller, p),
            "authRememberLogin" => self.rpc_auth_remember_login(caller, p).await,
            "authForgetLogin" => self.rpc_auth_forget_login(p).await,
            "authRegister" => self.rpc_auth_register(caller, p).await,
            "authSendTokenToEmail" => self.rpc_auth_send_token_to_email(p).await,
            "authResetPassword" => self.rpc_auth_reset_password(p).await,
            "disconnectSession" | "playerLogout" => self.rpc_disconnect_session(caller, p),
            "oidcLogout" => self.rpc_oidc_logout(caller).await,
            "connectSetUserData" => self.rpc_connect_set_user_data(caller, p),
            "sendFeedback" => self.rpc_send_feedback(caller, p).await,

            // --- Account (6) ---
            "serverInfo" => self.rpc_server_info(caller).await,
            "deckShareSet" => self.rpc_deck_share_set(caller, p).await,
            "deckSharedList" => self.rpc_deck_shared_list(caller).await,
            "deckSharedGet" => self.rpc_deck_shared_get(caller, p).await,
            "reportPlayer" => self.rpc_report_player(caller, p).await,
            "clientReportError" => self.rpc_client_report_error(caller, p).await,

            // --- MyAccount (5) ---
            "accountEmailStatus" => self.rpc_account_email_status(caller).await,
            "accountEmailVerifyStart" => self.rpc_account_email_verify_start(caller).await,
            "accountEmailVerify" => self.rpc_account_email_verify(caller, p).await,
            "accountExport" => self.rpc_account_export(caller).await,
            "accountDelete" => self.rpc_account_delete(caller, p).await,

            // --- Access (17) ---
            "adminAudit" => self.rpc_admin_audit(caller, p).await,
            "adminAccess" => self.rpc_admin_access(caller).await,
            "adminAccessPreview" => self.rpc_admin_access_preview(caller, p).await,
            "adminSetAccessMode" => self.rpc_admin_set_access_mode(caller, p).await,
            "adminAllowAdd" => self.rpc_admin_allow_add(caller, p).await,
            "adminAllowRemovePreview" => self.rpc_admin_allow_remove_preview(caller, p).await,
            "adminAllowRemove" => self.rpc_admin_allow_remove(caller, p).await,
            "adminInviteCreate" => self.rpc_admin_invite_create(caller, p).await,
            "adminInviteRevoke" => self.rpc_admin_invite_revoke(caller, p).await,
            "adminAccessDecide" => self.rpc_admin_access_decide(caller, p).await,
            "adminSetNotice" => self.rpc_admin_set_notice(caller, p).await,
            "inviteCheck" => self.rpc_invite_check(p).await,
            "githubStart" => self.rpc_github_start(),
            "githubFinish" => self.rpc_github_finish(p).await,
            "oidcStart" => self.rpc_oidc_start(),
            "oidcFinish" => self.rpc_oidc_finish(p).await,
            "accessRequest" => self.rpc_access_request(caller, p).await,

            // --- Staff (4) ---
            "staffMe" => self.rpc_staff_me(caller).await,
            "adminStaff" => self.rpc_admin_staff(caller).await,
            "adminStaffGrant" => self.rpc_admin_staff_grant(caller, p).await,
            "adminStaffRevoke" => self.rpc_admin_staff_revoke(caller, p).await,

            // --- Accounts (9) ---
            "adminAccounts" => self.rpc_admin_accounts(caller, p).await,
            "adminAccount" => self.rpc_admin_account(caller, p).await,
            "adminResetCode" => self.rpc_admin_reset_code(caller, p).await,
            "adminAccountExport" => self.rpc_admin_account_export(caller, p).await,
            "adminDeleteAccount" => self.rpc_admin_delete_account(caller, p).await,
            "adminCareer" => self.rpc_admin_career(caller, p).await,
            "adminCareerRevoke" => self.rpc_admin_career_revoke(caller, p).await,
            "adminFeedback" => self.rpc_admin_feedback(caller, p).await,
            "adminFeedbackMark" => self.rpc_admin_feedback_mark(caller, p).await,

            // --- Settings (5) ---
            "adminSettings" => self.rpc_admin_settings(caller).await,
            "adminSetSetting" => self.rpc_admin_set_setting(caller, p).await,
            "adminMaintenance" => self.rpc_admin_maintenance(caller, p).await,
            "adminMaintenanceCancel" => self.rpc_admin_maintenance_cancel(caller).await,
            "adminDiscordTest" => self.rpc_admin_discord_test(caller, p).await,

            // --- Support (3) ---
            "supportStatus" => self.rpc_support_status(caller).await,
            "profileSetLook" => self.rpc_profile_set_look(caller, p).await,
            "profileLooks" => self.rpc_profile_looks(caller, p).await,

            _ => Outcome::error(METHOD_NOT_FOUND, "Unknown session/platform method"),
        }
    }

    // -------------------------------------------------------------------------
    // Session RPCs (16)
    // -------------------------------------------------------------------------

    fn rpc_ping(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let mut live = self.live.lock().unwrap();
        if let Some(sid) =
            params.first().and_then(Value::as_str).filter(|s| !s.is_empty()).or(caller.session_id.as_deref())
        {
            if let Some(sess) = live.sessions.get_mut(sid) {
                sess.info.last_activity = now_ms();
                return Outcome::Result(Value::Bool(true));
            }
            // If connection has a session, keep it alive
            if let Some(conn_sid) = live.by_connection.get(&caller.connection).cloned() {
                if let Some(sess) = live.sessions.get_mut(&conn_sid) {
                    sess.info.last_activity = now_ms();
                    return Outcome::Result(Value::Bool(true));
                }
            }
        }
        Outcome::Result(Value::Bool(true))
    }

    fn rpc_set_capabilities(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let Some(arr) = params.first().and_then(Value::as_array) else {
            return Outcome::error(INVALID_PARAMS, "capabilities must be an array");
        };
        let mut accepted = Vec::new();
        for item in arr {
            if let Some(cap) = item.as_str() {
                if cap == "stateDiffs" || cap == "gameHost" || cap.starts_with("gameHost:") {
                    accepted.push(cap.to_string());
                }
            }
        }
        let mut live = self.live.lock().unwrap();
        if let Some(conn) = live.connections.get_mut(&caller.connection) {
            conn.capabilities = accepted.clone();
        }
        if let Some(sid) = live.by_connection.get(&caller.connection).cloned() {
            if let Some(sess) = live.sessions.get_mut(&sid) {
                sess.info.capabilities = accepted.clone();
            }
        }
        Outcome::Result(json!(accepted))
    }

    async fn rpc_connect_user(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let raw_name = p_str(params, 0).trim().to_string();
        let password = p_str(params, 1).to_string();
        let client_sid = p_str(params, 2).trim().to_string();
        let restore_id = p_str(params, 3).trim().to_string();
        let remember_token = p_str(params, 6).trim().to_string();

        if raw_name.is_empty() && restore_id.is_empty() {
            return Outcome::error(INVALID_PARAMS, "userName is required");
        }
        if !password.is_empty() && restore_id.is_empty() && remember_token.is_empty() && self.config.oidc_only {
            return Outcome::error(INVALID_PARAMS, "Password sign-in is disabled; use OIDC");
        }

        let now = now_ms();
        let canonical_name: String;

        // 1. Trusted single sign-on proxy header
        if let Some(signed_on) = &caller.signed_on {
            if !raw_name.is_empty() && !signed_on.eq_ignore_ascii_case(&raw_name) {
                return Outcome::error(
                    INVALID_PARAMS,
                    format!("You are signed on as {signed_on}. Sign out of SSO to use another account."),
                );
            }
            canonical_name = self.ensure_sso_account(signed_on).await;
        }
        // 2. Restore session token
        else if !restore_id.is_empty() {
            let restored = {
                let mut live = self.live.lock().unwrap();
                live.restore_tokens.get(&restore_id).filter(|(_, exp)| *exp > now).map(|(u, _)| u.clone()).or_else(
                    || {
                        live.restore_tokens.retain(|_, (_, exp)| *exp > now);
                        None
                    },
                )
            };
            let Some(user) = restored else {
                return Outcome::Result(Value::Bool(false));
            };
            if !raw_name.is_empty() && !user.eq_ignore_ascii_case(&raw_name) {
                return Outcome::Result(Value::Bool(false));
            }
            canonical_name = user;
        }
        // 3. Accounts enabled
        else if self.config.accounts {
            if !remember_token.is_empty() {
                match self.verify_remember_token(&raw_name, &remember_token, now).await {
                    Some(name) => canonical_name = name,
                    None => return Outcome::Result(Value::Bool(false)),
                }
            } else {
                if self.config.passwords_off {
                    return Outcome::error(NOT_AUTHORIZED, "Password sign-in is disabled");
                }
                let ip_key = format!("ip:{}", caller.ip);
                let name_key = format!("name:{}", raw_name.to_lowercase());
                if let Some(wait_ms) = self.check_throttle(&ip_key, &name_key, now) {
                    return Outcome::error(
                        RATE_LIMITED,
                        format!("Too many failed sign-ins. Try again in {} s", (wait_ms + 999) / 1000),
                    );
                }
                match self.verify_password(&raw_name, &password, now).await {
                    Ok(name) => {
                        self.record_login_success(&ip_key, &name_key);
                        canonical_name = name;
                    }
                    Err(msg) => {
                        self.record_login_failure(&ip_key, &name_key, now);
                        if msg.is_empty() {
                            return Outcome::Result(Value::Bool(false));
                        }
                        return Outcome::error(NOT_AUTHORIZED, msg);
                    }
                }
            }

            // Enforce allowlist mode
            if self.current_access_mode().await == "allowlist" && !self.is_allowlisted(&canonical_name).await {
                return Outcome::error(NOT_AUTHORIZED, "This server is allowlist only");
            }
        }
        // 4. Guest / no-accounts mode
        else {
            if raw_name.len() < self.config.min_user_name_length as usize
                || raw_name.len() > self.config.max_user_name_length as usize
            {
                return Outcome::error(
                    INVALID_PARAMS,
                    format!(
                        "Name must be {} to {} characters",
                        self.config.min_user_name_length, self.config.max_user_name_length
                    ),
                );
            }
            canonical_name = raw_name;
        }

        // Update lastConnection if account exists
        let _ = sqlx::query("UPDATE authorized_user SET lastConnection = ? WHERE name = ?")
            .bind(format_date(now))
            .bind(&canonical_name)
            .execute(&self.accounts)
            .await;

        let sid = if client_sid.is_empty() { uuid::Uuid::new_v4().to_string() } else { client_sid };
        self.establish_session(caller, sid, canonical_name, false, self.config.accounts, now);
        Outcome::Result(Value::Bool(true))
    }

    fn rpc_connect_admin(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let password = p_str(params, 0);
        let client_sid = p_str(params, 1).trim().to_string();
        if self.config.admin_password.is_empty() {
            return Outcome::Result(Value::Bool(false));
        }
        let now = now_ms();
        let ip_key = format!("admin:{}", caller.ip);
        if let Some(wait_ms) = self.check_throttle(&ip_key, &ip_key, now) {
            return Outcome::error(
                RATE_LIMITED,
                format!("Too many failed admin logins. Try again in {} s", (wait_ms + 999) / 1000),
            );
        }
        if !ct_eq(password.as_bytes(), self.config.admin_password.as_bytes()) {
            self.record_login_failure(&ip_key, &ip_key, now);
            return Outcome::Result(Value::Bool(false));
        }
        self.record_login_success(&ip_key, &ip_key);
        let sid = if client_sid.is_empty() { uuid::Uuid::new_v4().to_string() } else { client_sid };
        self.establish_session(caller, sid, "Admin".to_string(), true, false, now);
        Outcome::Result(Value::Bool(true))
    }

    fn establish_session(&self, caller: &Caller, sid: String, user_name: String, admin: bool, account: bool, now: i64) {
        let mut live = self.live.lock().unwrap();
        let key = user_name.to_lowercase();
        // Evict any existing session for this user on another connection (CloseCode 4001)
        if let Some(old_sid) = live.by_user.remove(&key) {
            if let Some(old_sess) = live.sessions.remove(&old_sid) {
                live.by_connection.remove(&old_sess.info.connection_id);
                if old_sess.info.connection_id != caller.connection {
                    if let Some(conn) = live.connections.get(&old_sess.info.connection_id) {
                        let _ = conn.tx.send(PushEvent::Close { code: 4001, reason: "Signed in elsewhere".into() });
                    }
                }
            }
        }
        // Clear any previous session on this connection
        if let Some(prev_sid) = live.by_connection.remove(&caller.connection) {
            live.sessions.remove(&prev_sid);
        }

        let restore_token = random_hex(24);
        live.restore_tokens.insert(restore_token.clone(), (user_name.clone(), now + RESTORE_TTL_MS));
        let user_data = live.user_data.get(&key).cloned().unwrap_or_else(|| json!({}));
        let capabilities = live.connections.get(&caller.connection).map(|c| c.capabilities.clone()).unwrap_or_default();

        let info = OnlineSessionInfo {
            session_id: sid.clone(),
            user_name: user_name.clone(),
            admin,
            account,
            connection_id: caller.connection,
            ip: caller.ip.clone(),
            connected_at: now,
            last_activity: now,
            state: "Connected".into(),
            playing: String::new(),
            user_data,
            capabilities,
        };
        live.by_user.insert(key, sid.clone());
        live.by_connection.insert(caller.connection, sid.clone());
        live.sessions.insert(sid, ActiveSession { info, restore_token, oidc_token: None, oidc_exp: 0 });
    }

    fn rpc_session_get_restore_token(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let live = self.live.lock().unwrap();
        let sid = p_opt_str(params, 0)
            .or_else(|| caller.session_id.clone())
            .or_else(|| live.by_connection.get(&caller.connection).cloned());
        if let Some(sess) = sid.and_then(|s| live.sessions.get(&s)) {
            return Outcome::Result(Value::String(sess.restore_token.clone()));
        }
        Outcome::error(NOT_AUTHORIZED, "Log in before asking for a restore token")
    }

    fn rpc_session_user_name(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let live = self.live.lock().unwrap();
        let sid = p_opt_str(params, 0)
            .or_else(|| caller.session_id.clone())
            .or_else(|| live.by_connection.get(&caller.connection).cloned());
        if let Some(sess) = sid.and_then(|s| live.sessions.get(&s)) {
            return Outcome::Result(Value::String(sess.info.user_name.clone()));
        }
        if let Some(user) = &caller.user {
            return Outcome::Result(Value::String(user.clone()));
        }
        Outcome::error(NOT_AUTHORIZED, "Log in first")
    }

    async fn rpc_auth_remember_login(&self, caller: &Caller, _params: &[Value]) -> Outcome {
        if !self.config.accounts {
            return Outcome::error(INVALID_PARAMS, "This server has no accounts to remember");
        }
        let Some(user) = self.session_user(caller) else {
            return Outcome::error(NOT_AUTHORIZED, "Log in first");
        };
        let raw_token = random_hex(32);
        let hash = sha256_hex(raw_token.as_bytes());
        let now = now_ms();
        if let Err(e) = sqlx::query("INSERT INTO remembered_login (tokenHash, name, lastUsed) VALUES (?, ?, ?)")
            .bind(&hash)
            .bind(&user)
            .bind(now)
            .execute(&self.accounts)
            .await
        {
            warn!("remembered_login insert failed: {e}");
            return Outcome::error(INTERNAL_ERROR, "Could not save remembered login");
        }
        Outcome::Result(Value::String(raw_token))
    }

    async fn rpc_auth_forget_login(&self, params: &[Value]) -> Outcome {
        let user = p_str(params, 0).trim();
        let token = p_str(params, 1).trim();
        if !token.is_empty() {
            let hash = sha256_hex(token.as_bytes());
            let _ = sqlx::query("DELETE FROM remembered_login WHERE tokenHash = ? AND name = ?")
                .bind(&hash)
                .bind(user)
                .execute(&self.accounts)
                .await;
        }
        Outcome::Result(Value::Bool(true))
    }

    async fn rpc_auth_register(&self, caller: &Caller, params: &[Value]) -> Outcome {
        if !self.config.accounts {
            return Outcome::error(INVALID_PARAMS, "Accounts are disabled on this server");
        }
        let name = p_str(params, 1).trim().to_string();
        let mut password = p_str(params, 2).to_string();
        let email = p_str(params, 3).trim().to_string();
        let invite_code = p_opt_str(params, 4);
        let _turnstile = p_opt_str(params, 5);

        let now = now_ms();
        if !self.take_rate_slot(&format!("register:{}", caller.ip), now, REGISTER_PER_HOUR) {
            return Outcome::error(RATE_LIMITED, "Too many registrations from this address. Try again later.");
        }

        if name.len() < self.config.min_user_name_length as usize
            || name.len() > self.config.max_user_name_length as usize
            || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        {
            return Outcome::error(
                INVALID_PARAMS,
                format!(
                    "Name must be {} to {} letters, numbers, _ or -",
                    self.config.min_user_name_length, self.config.max_user_name_length
                ),
            );
        }
        if email.is_empty() || !email.contains('@') {
            return Outcome::error(INVALID_PARAMS, "A valid email address is required");
        }
        if password.is_empty() {
            password = random_hex(12);
        }
        if password.len() < self.config.min_password_length as usize
            || password.len() > self.config.max_password_length as usize
        {
            return Outcome::error(
                INVALID_PARAMS,
                format!(
                    "Password must be {} to {} characters",
                    self.config.min_password_length, self.config.max_password_length
                ),
            );
        }

        // Check invite / allowlist policy
        let reg_open = self.setting_value("registration").await.unwrap_or_else(|| "open".into()) == "open";
        let allowlist_mode = self.current_access_mode().await == "allowlist";
        let is_owner = !self.config.owner.is_empty() && name.eq_ignore_ascii_case(&self.config.owner);
        if (!reg_open || allowlist_mode) && !is_owner {
            let listed = self.is_listed_name_or_email(&name, &email).await;
            if !listed {
                let Some(code) = invite_code.as_deref().filter(|c| !c.is_empty()) else {
                    return Outcome::error(INVALID_PARAMS, "An invite code or allowlist entry is required");
                };
                if let Err(reason) = self.consume_invite(code, &name, now).await {
                    return Outcome::error(INVALID_PARAMS, reason);
                }
                let _ = sqlx::query(
                    "INSERT INTO `allow_entry` (`name`, `email`, `note`, `addedBy`, `addedAt`) VALUES (?, ?, ?, ?, ?)",
                )
                .bind(&name)
                .bind(&email)
                .bind(format!("invite {code}"))
                .bind("invite")
                .bind(now)
                .execute(&self.admin)
                .await;
            }
        }

        let exists: Option<String> = sqlx::query_scalar("SELECT name FROM authorized_user WHERE name = ? OR email = ?")
            .bind(&name)
            .bind(&email)
            .fetch_optional(&self.accounts)
            .await
            .ok()
            .flatten();
        if exists.is_some() {
            return Outcome::error(INVALID_PARAMS, "That user name or email is already registered");
        }

        let salt = random_bytes(16);
        let digest = shiro_hash(&password, &salt, SHIRO_ITERATIONS);
        let password_b64 = base64_encode(&digest);
        let salt_b64 = base64_encode(&salt);

        if let Err(e) = sqlx::query(
            "INSERT INTO authorized_user (name, password, salt, hashAlgorithm, hashIterations, email, active) \
             VALUES (?, ?, ?, 'SHA-256', ?, ?, 1)",
        )
        .bind(&name)
        .bind(&password_b64)
        .bind(&salt_b64)
        .bind(SHIRO_ITERATIONS)
        .bind(&email)
        .execute(&self.accounts)
        .await
        {
            warn!("authRegister insert failed: {e}");
            return Outcome::error(INVALID_PARAMS, "Could not register account");
        }
        Outcome::Result(Value::Bool(true))
    }

    async fn rpc_auth_send_token_to_email(&self, params: &[Value]) -> Outcome {
        let email = p_str(params, 1).trim().to_string();
        if email.is_empty() {
            return Outcome::error(INVALID_PARAMS, "Email is required");
        }
        if let Ok(Some(name)) = sqlx::query_scalar::<_, String>("SELECT name FROM authorized_user WHERE email = ?")
            .bind(&email)
            .fetch_optional(&self.accounts)
            .await
        {
            let code = random_six_digits();
            self.live.lock().unwrap().reset_codes.insert(
                email.to_lowercase(),
                CodeEntry { code, email: name, expires_at: now_ms() + CODE_TTL_MS, tries: 0 },
            );
        }
        // Always succeed so email addresses cannot be probed
        Outcome::Result(Value::Bool(true))
    }

    async fn rpc_auth_reset_password(&self, params: &[Value]) -> Outcome {
        let email = p_str(params, 1).trim().to_lowercase();
        let token = p_str(params, 2).trim().to_string();
        let password = p_str(params, 3).to_string();

        if password.len() < self.config.min_password_length as usize
            || password.len() > self.config.max_password_length as usize
        {
            return Outcome::error(
                INVALID_PARAMS,
                format!(
                    "Password must be {} to {} characters",
                    self.config.min_password_length, self.config.max_password_length
                ),
            );
        }

        let now = now_ms();
        let account_name = {
            let mut live = self.live.lock().unwrap();
            let Some(entry) = live.reset_codes.get_mut(&email) else {
                return Outcome::error(INVALID_PARAMS, "Invalid or expired reset code");
            };
            if entry.expires_at < now || entry.tries >= MAX_CODE_TRIES {
                live.reset_codes.remove(&email);
                return Outcome::error(INVALID_PARAMS, "Reset code has expired");
            }
            entry.tries += 1;
            if !ct_eq(entry.code.as_bytes(), token.as_bytes()) {
                return Outcome::error(INVALID_PARAMS, "Wrong reset code");
            }
            let name = entry.email.clone();
            live.reset_codes.remove(&email);
            name
        };

        let salt = random_bytes(16);
        let digest = shiro_hash(&password, &salt, SHIRO_ITERATIONS);
        let _ = sqlx::query(
            "UPDATE authorized_user SET password = ?, salt = ?, hashAlgorithm = 'SHA-256', hashIterations = ? WHERE name = ?",
        )
        .bind(base64_encode(&digest))
        .bind(base64_encode(&salt))
        .bind(SHIRO_ITERATIONS)
        .bind(&account_name)
        .execute(&self.accounts)
        .await;
        // Password change revokes remembered logins
        let _ = sqlx::query("DELETE FROM remembered_login WHERE name = ?")
            .bind(&account_name)
            .execute(&self.accounts)
            .await;
        Outcome::Result(Value::Bool(true))
    }

    fn rpc_disconnect_session(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let mut live = self.live.lock().unwrap();
        let sid = p_opt_str(params, 0)
            .or_else(|| caller.session_id.clone())
            .or_else(|| live.by_connection.get(&caller.connection).cloned());
        if let Some(sid) = sid {
            if let Some(sess) = live.sessions.remove(&sid) {
                live.by_connection.remove(&sess.info.connection_id);
                let key = sess.info.user_name.to_lowercase();
                if live.by_user.get(&key).map(String::as_str) == Some(sid.as_str()) {
                    live.by_user.remove(&key);
                }
            }
        }
        Outcome::Result(Value::Bool(true))
    }

    async fn rpc_oidc_logout(&self, caller: &Caller) -> Outcome {
        let Some(issuer) = &self.config.oidc_issuer else {
            return Outcome::Result(Value::Null);
        };
        let Some(user) = self.session_user(caller) else {
            return Outcome::Result(Value::Null);
        };
        let token_opt = {
            let live = self.live.lock().unwrap();
            live.by_user
                .get(&user.to_lowercase())
                .and_then(|sid| live.sessions.get(sid))
                .and_then(|s| s.oidc_token.clone().map(|t| (t, s.oidc_exp)))
        };
        let token_opt = match token_opt {
            Some(t) => Some(t),
            None => sqlx::query("SELECT `lastToken`, `lastTokenExp` FROM `oidc_link` WHERE `account` = ?")
                .bind(&user)
                .fetch_optional(&self.admin)
                .await
                .ok()
                .flatten()
                .and_then(|r| {
                    let t: Option<String> = r.try_get(0).ok()?;
                    let exp: i64 = r.try_get(1).unwrap_or(0);
                    t.map(|tok| (tok, exp))
                }),
        };
        let Some((raw, exp)) = token_opt else {
            return Outcome::Result(Value::Null);
        };
        let state = random_hex(16);
        let url = format!(
            "{}/logout?id_token_hint={}&post_logout_redirect_uri={}&state={}",
            issuer.trim_end_matches('/'),
            url_encode(&raw),
            url_encode(&self.config.public_url),
            state
        );
        Outcome::Result(json!({
            "url": url,
            "state": state,
            "expired": exp > 0 && exp * 1000 < now_ms(),
        }))
    }

    fn rpc_connect_set_user_data(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let Some(user) = self.session_user(caller) else {
            return Outcome::error(NOT_AUTHORIZED, "Log in first");
        };
        let data = params.get(2).cloned().unwrap_or_else(|| json!({}));
        let mut live = self.live.lock().unwrap();
        let key = user.to_lowercase();
        live.user_data.insert(key.clone(), data.clone());
        if let Some(sid) = live.by_user.get(&key).cloned() {
            if let Some(sess) = live.sessions.get_mut(&sid) {
                sess.info.user_data = data;
            }
        }
        Outcome::Result(Value::Bool(true))
    }

    async fn rpc_send_feedback(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let user = self.session_user(caller).unwrap_or_else(|| p_str(params, 1).to_string());
        if user.is_empty() {
            return Outcome::error(NOT_AUTHORIZED, "Log in first");
        }
        let now = now_ms();
        if !self.take_rate_slot(&format!("feedback:{}", user.to_lowercase()), now, FEEDBACK_PER_HOUR) {
            return Outcome::error(RATE_LIMITED, "Thanks! That's plenty for now. Try again in an hour.");
        }
        let title = p_str(params, 2);
        let kind = p_str(params, 3);
        let message = p_str(params, 4);
        let context = p_str(params, 5);
        let _ = sqlx::query(
            "INSERT INTO `admin_feedback` (`createdAt`, `userName`, `type`, `title`, `message`, `context`, `status`) \
             VALUES (?, ?, ?, ?, ?, ?, 'new')",
        )
        .bind(now)
        .bind(&user)
        .bind(kind)
        .bind(title)
        .bind(message)
        .bind(context)
        .execute(&self.admin)
        .await;
        Outcome::Result(Value::Bool(true))
    }

    // -------------------------------------------------------------------------
    // Account RPCs (6)
    // -------------------------------------------------------------------------

    async fn rpc_server_info(&self, caller: &Caller) -> Outcome {
        let access_mode = if self.config.accounts { self.current_access_mode().await } else { "open".to_string() };
        let notice = self.current_notice().await;
        let reg = self.setting_value("registration").await.unwrap_or_else(|| "open".into());
        let shared_decks_on = self.setting_value("sharedDecks").await.unwrap_or_else(|| "on".into()) != "off";
        let career_on =
            !self.config.career_env_off && self.setting_value("career").await.unwrap_or_else(|| "on".into()) != "off";
        let support_on = self.setting_value("support.enabled").await.unwrap_or_else(|| "on".into()) != "off";
        let kofi_url = self.setting_value("support.kofiUrl").await.unwrap_or_default();
        let sponsors_url = self.setting_value("support.sponsorsUrl").await.unwrap_or_default();

        let owner_pending = if self.config.accounts && !self.config.passwords_off && !self.config.owner.is_empty() {
            sqlx::query_scalar::<_, String>("SELECT name FROM authorized_user WHERE name = ?")
                .bind(&self.config.owner)
                .fetch_optional(&self.accounts)
                .await
                .ok()
                .flatten()
                .is_none()
        } else {
            false
        };

        let maint = self.maintenance_plan();
        let sign_on_enabled = self.config.trusted_header.is_some();
        let sign_on_only = self.config.accounts && sign_on_enabled && self.config.passwords_off;
        let github = self.config.accounts
            && !sign_on_only
            && self.config.github_client_id.is_some()
            && self.config.github_client_secret.is_some();
        let oidc = self.config.accounts
            && !sign_on_only
            && self.config.oidc_issuer.is_some()
            && self.config.oidc_client_id.is_some();

        let mut obj = Map::new();
        obj.insert("accounts".into(), json!(self.config.accounts));
        obj.insert("mail".into(), json!(self.config.mail_configured));
        obj.insert("testMode".into(), json!(self.config.test_mode));
        obj.insert("serverName".into(), json!(self.config.server_name));
        obj.insert("minUserNameLength".into(), json!(self.config.min_user_name_length));
        obj.insert("maxUserNameLength".into(), json!(self.config.max_user_name_length));
        obj.insert("minPasswordLength".into(), json!(self.config.min_password_length));
        obj.insert("maxPasswordLength".into(), json!(self.config.max_password_length));
        obj.insert("deckSync".into(), json!(self.config.accounts));
        obj.insert("sharedDecks".into(), json!(self.config.accounts && shared_decks_on));
        obj.insert("career".into(), json!(self.config.accounts && career_on));
        obj.insert("rustEngine".into(), json!(self.config.rust_engine_opt_in));
        obj.insert("access".into(), json!(access_mode));
        obj.insert("notice".into(), json!(notice));
        obj.insert("ownerPending".into(), json!(owner_pending));
        obj.insert("github".into(), json!(github));
        if self.config.accounts && sign_on_enabled {
            if let Some(s) = &caller.signed_on {
                obj.insert("signOn".into(), json!(s));
            }
            obj.insert("signOnOnly".into(), json!(sign_on_only));
        } else {
            obj.insert("signOnOnly".into(), json!(false));
        }
        obj.insert("oidc".into(), json!(oidc));
        obj.insert("oidcName".into(), json!(self.config.oidc_name));
        obj.insert("oidcOnly".into(), json!(oidc && self.config.oidc_only));
        obj.insert("registration".into(), json!(reg));
        obj.insert("maintenanceAt".into(), json!(maint.as_ref().map(|m| m.starts_at).unwrap_or(0)));
        obj.insert("maintenanceMessage".into(), json!(maint.as_ref().map(|m| m.message.as_str()).unwrap_or("")));
        obj.insert("gamesRunning".into(), json!(0));
        obj.insert("maxGames".into(), json!(64));
        obj.insert("gamesWaiting".into(), json!(0));
        if let Some(k) = &self.config.turnstile_site_key {
            obj.insert("turnstileSiteKey".into(), json!(k));
        }
        if let Some(e) = &self.config.contact_email {
            obj.insert("contactEmail".into(), json!(e));
        }
        obj.insert(
            "support".into(),
            json!(
                support_on
                    && (!kofi_url.is_empty()
                        || !sponsors_url.is_empty()
                        || !self.config.kofi_token.is_empty()
                        || !self.config.github_sponsors_secret.is_empty())
            ),
        );
        Outcome::Result(Value::Object(obj))
    }

    async fn rpc_deck_share_set(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let Some(owner) = self.session_user(caller) else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let deck_id = p_str(params, 0).trim();
        let shared = params.get(1).and_then(Value::as_bool).unwrap_or(false);
        if deck_id.is_empty() {
            return Outcome::error(INVALID_PARAMS, "deckId is required");
        }
        let owner_lc = owner.to_lowercase();
        let key = format!("{owner_lc}/{deck_id}");
        if !shared {
            let _ = sqlx::query("DELETE FROM `web_deck_share` WHERE `key` = ?").bind(&key).execute(&self.decks).await;
            return Outcome::Result(Value::Bool(false));
        }
        let exists: Option<i64> = sqlx::query_scalar("SELECT 1 FROM `web_deck` WHERE `key` = ? AND `deleted` = 0")
            .bind(&key)
            .fetch_optional(&self.decks)
            .await
            .ok()
            .flatten();
        if exists.is_none() {
            return Outcome::error(INVALID_PARAMS, "Deck is not synced to your account");
        }
        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM `web_deck_share` WHERE `owner` = ?")
            .bind(&owner_lc)
            .fetch_one(&self.decks)
            .await
            .unwrap_or(0);
        if count >= MAX_SHARED_DECKS {
            return Outcome::error(INVALID_PARAMS, format!("At most {MAX_SHARED_DECKS} shared decks per account"));
        }
        let _ = sqlx::query(
            "INSERT OR REPLACE INTO `web_deck_share` (`key`, `owner`, `ownerName`, `deckId`, `sharedAt`) \
             VALUES (?, ?, ?, ?, ?)",
        )
        .bind(&key)
        .bind(&owner_lc)
        .bind(&owner)
        .bind(deck_id)
        .bind(now_ms())
        .execute(&self.decks)
        .await;
        Outcome::Result(Value::Bool(true))
    }

    async fn rpc_deck_shared_list(&self, caller: &Caller) -> Outcome {
        let Some(viewer) = self.session_user(caller) else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let rows = sqlx::query(
            "SELECT s.`ownerName`, s.`deckId`, s.`sharedAt`, d.`name`, d.`updatedAt`, d.`data` \
             FROM `web_deck_share` s \
             JOIN `web_deck` d ON d.`key` = s.`key` \
             WHERE d.`deleted` = 0 \
             ORDER BY d.`updatedAt` DESC",
        )
        .fetch_all(&self.decks)
        .await
        .unwrap_or_default();
        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            let owner_name: String = row.try_get(0).unwrap_or_default();
            let deck_id: String = row.try_get(1).unwrap_or_default();
            let shared_at: i64 = row.try_get(2).unwrap_or(0);
            let name: String = row.try_get(3).unwrap_or_default();
            let updated_at: i64 = row.try_get(4).unwrap_or(0);
            let data: String = row.try_get(5).unwrap_or_default();
            let meta = deck_metadata_from_json(&data);
            out.push(json!({
                "owner": owner_name,
                "mine": owner_name.eq_ignore_ascii_case(&viewer),
                "deckId": deck_id,
                "name": name,
                "format": meta.0,
                "colors": meta.1,
                "mainCount": meta.2,
                "sideCount": meta.3,
                "sharedAt": shared_at,
                "updatedAt": updated_at,
            }));
        }
        Outcome::Result(Value::Array(out))
    }

    async fn rpc_deck_shared_get(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let Some(viewer) = self.session_user(caller) else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        let owner = p_str(params, 0).trim();
        let deck_id = p_str(params, 1).trim();
        let key = format!("{}/{deck_id}", owner.to_lowercase());
        let row = sqlx::query(
            "SELECT s.`ownerName`, s.`deckId`, s.`sharedAt`, d.`name`, d.`updatedAt`, d.`data` \
             FROM `web_deck_share` s \
             JOIN `web_deck` d ON d.`key` = s.`key` \
             WHERE s.`key` = ? AND d.`deleted` = 0",
        )
        .bind(&key)
        .fetch_optional(&self.decks)
        .await
        .ok()
        .flatten();
        let Some(row) = row else {
            return Outcome::Result(Value::Null);
        };
        let owner_name: String = row.try_get(0).unwrap_or_default();
        let deck_id: String = row.try_get(1).unwrap_or_default();
        let shared_at: i64 = row.try_get(2).unwrap_or(0);
        let name: String = row.try_get(3).unwrap_or_default();
        let updated_at: i64 = row.try_get(4).unwrap_or(0);
        let data: String = row.try_get(5).unwrap_or_default();
        let meta = deck_metadata_from_json(&data);
        Outcome::Result(json!({
            "owner": owner_name,
            "mine": owner_name.eq_ignore_ascii_case(&viewer),
            "deckId": deck_id,
            "name": name,
            "format": meta.0,
            "colors": meta.1,
            "mainCount": meta.2,
            "sideCount": meta.3,
            "sharedAt": shared_at,
            "updatedAt": updated_at,
            "data": data,
        }))
    }

    async fn rpc_report_player(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let Some(reporter) = self.session_user(caller) else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in to report a player");
        };
        let reported = p_str(params, 0).trim();
        let reason = p_str(params, 1).trim();
        let details = p_str(params, 2).trim();
        let game_id = p_opt_str(params, 3);
        if reported.is_empty() || reason.is_empty() {
            return Outcome::error(INVALID_PARAMS, "userName and reason are required");
        }
        let open_count: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM `player_report` WHERE `reporter` = ? AND `open` = 1")
                .bind(&reporter)
                .fetch_one(&self.reports)
                .await
                .unwrap_or(0);
        if open_count >= MAX_OPEN_REPORTS_PER_REPORTER {
            return Outcome::error(INVALID_PARAMS, "Too many open reports");
        }
        let res = sqlx::query(
            "INSERT INTO `player_report` (`reporter`, `reported`, `reason`, `details`, `gameId`, `createdAt`, `open`) \
             VALUES (?, ?, ?, ?, ?, ?, 1)",
        )
        .bind(&reporter)
        .bind(reported)
        .bind(reason)
        .bind(details)
        .bind(game_id)
        .bind(now_ms())
        .execute(&self.reports)
        .await;
        match res {
            Ok(r) => Outcome::Result(json!(r.last_insert_rowid())),
            Err(e) => Outcome::error(INTERNAL_ERROR, format!("Could not save report: {e}")),
        }
    }

    async fn rpc_client_report_error(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let Some(report) = params.first().and_then(Value::as_object) else {
            return Outcome::error(INVALID_PARAMS, "report object is required");
        };
        let message = report.get("message").and_then(Value::as_str).unwrap_or("").trim();
        if message.is_empty() {
            return Outcome::Result(Value::Bool(false));
        }
        let source = report.get("source").and_then(Value::as_str).unwrap_or("client");
        let path = report.get("path").and_then(Value::as_str).unwrap_or("");
        let stack = report.get("stack").and_then(Value::as_str).unwrap_or("");
        let app_version = report.get("appVersion").and_then(Value::as_str).unwrap_or("");
        let user_agent = report.get("userAgent").and_then(Value::as_str).unwrap_or("");
        let context = report.get("context").and_then(Value::as_str).unwrap_or("");
        let fp = sha256_hex(format!("{source}|{path}|{message}").as_bytes());
        let now = now_ms();
        let last_user = self.session_user(caller);

        let existing: Option<(i64, bool)> =
            sqlx::query("SELECT `count`, `resolved` FROM `admin_client_error` WHERE `fingerprint` = ?")
                .bind(&fp)
                .fetch_optional(&self.admin)
                .await
                .ok()
                .flatten()
                .map(|r| (r.try_get(0).unwrap_or(0), r.try_get(1).unwrap_or(false)));

        if let Some((count, was_resolved)) = existing {
            let _ = sqlx::query(
                "UPDATE `admin_client_error` SET `count` = ?, `lastSeen` = ?, `lastUser` = ?, \
                 `resolved` = 0, `regressed` = ? WHERE `fingerprint` = ?",
            )
            .bind(count + 1)
            .bind(now)
            .bind(last_user)
            .bind(was_resolved)
            .bind(&fp)
            .execute(&self.admin)
            .await;
        } else {
            let _ = sqlx::query(
                "INSERT INTO `admin_client_error` (`fingerprint`, `message`, `source`, `path`, `stack`, \
                 `appVersion`, `userAgent`, `context`, `lastUser`, `count`, `firstSeen`, `lastSeen`, \
                 `resolved`, `regressed`) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, 1, ?, ?, 0, 0)",
            )
            .bind(&fp)
            .bind(message)
            .bind(source)
            .bind(path)
            .bind(stack)
            .bind(app_version)
            .bind(user_agent)
            .bind(context)
            .bind(last_user)
            .bind(now)
            .bind(now)
            .execute(&self.admin)
            .await;
        }
        Outcome::Result(Value::Bool(true))
    }

    // -------------------------------------------------------------------------
    // MyAccount RPCs (5)
    // -------------------------------------------------------------------------

    async fn rpc_account_email_status(&self, caller: &Caller) -> Outcome {
        let (name, email) = match self.require_account(caller).await {
            Ok(v) => v,
            Err(o) => return o,
        };
        let verified = self.is_email_verified(&name, &email).await;
        let github = sqlx::query_scalar::<_, i64>("SELECT 1 FROM `github_link` WHERE `account` = ?")
            .bind(&name)
            .fetch_optional(&self.admin)
            .await
            .ok()
            .flatten()
            .is_some();
        let oidc = sqlx::query_scalar::<_, i64>("SELECT 1 FROM `oidc_link` WHERE `account` = ?")
            .bind(&name)
            .fetch_optional(&self.admin)
            .await
            .ok()
            .flatten()
            .is_some();
        Outcome::Result(json!({
            "email": mask_email(&email),
            "verified": verified,
            "mail": self.config.mail_configured,
            "github": github,
            "oidc": oidc,
        }))
    }

    async fn rpc_account_email_verify_start(&self, caller: &Caller) -> Outcome {
        let (name, email) = match self.require_account(caller).await {
            Ok(v) => v,
            Err(o) => return o,
        };
        if email.is_empty() {
            return Outcome::error(INVALID_PARAMS, "This account has no email address");
        }
        let now = now_ms();
        if !self.take_rate_slot(&format!("verify:{}", name.to_lowercase()), now, 5) {
            return Outcome::error(RATE_LIMITED, "Too many verification codes sent. Wait an hour.");
        }
        let code = random_six_digits();
        self.live
            .lock()
            .unwrap()
            .email_codes
            .insert(name.to_lowercase(), CodeEntry { code, email, expires_at: now + CODE_TTL_MS, tries: 0 });
        Outcome::Result(Value::Bool(true))
    }

    async fn rpc_account_email_verify(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let (name, email) = match self.require_account(caller).await {
            Ok(v) => v,
            Err(o) => return o,
        };
        let code = p_str(params, 0).trim();
        let now = now_ms();
        let matched = {
            let mut live = self.live.lock().unwrap();
            let key = name.to_lowercase();
            let Some(entry) = live.email_codes.get_mut(&key) else {
                return Outcome::Result(Value::Bool(false));
            };
            if entry.expires_at < now || entry.tries >= MAX_CODE_TRIES {
                live.email_codes.remove(&key);
                return Outcome::Result(Value::Bool(false));
            }
            entry.tries += 1;
            if ct_eq(entry.code.as_bytes(), code.as_bytes()) {
                live.email_codes.remove(&key);
                true
            } else {
                false
            }
        };
        if matched {
            let _ = sqlx::query("INSERT OR REPLACE INTO email_verified (name, email, verifiedAt) VALUES (?, ?, ?)")
                .bind(&name)
                .bind(&email)
                .bind(now)
                .execute(&self.accounts)
                .await;
        }
        Outcome::Result(Value::Bool(matched))
    }

    async fn rpc_account_export(&self, caller: &Caller) -> Outcome {
        let (name, _) = match self.require_account(caller).await {
            Ok(v) => v,
            Err(o) => return o,
        };
        Outcome::Result(Value::String(self.export_account_json(&name).await))
    }

    async fn rpc_account_delete(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let (name, _) = match self.require_account(caller).await {
            Ok(v) => v,
            Err(o) => return o,
        };
        if !self.config.owner.is_empty() && name.eq_ignore_ascii_case(&self.config.owner) {
            return Outcome::error(
                INVALID_PARAMS,
                "The server's owner (XMAGE_OWNER) can't delete their own account here.",
            );
        }
        let password = p_str(params, 0);
        let confirm = p_str(params, 1).trim();
        if confirm != name {
            return Outcome::error(INVALID_PARAMS, format!("Type your account name, {name}, exactly as it is."));
        }
        let now = now_ms();
        if !self.take_rate_slot(&format!("delete:{}", name.to_lowercase()), now, DELETE_TRIES_PER_HOUR) {
            return Outcome::error(RATE_LIMITED, "Too many tries. Wait an hour.");
        }
        let linked = sqlx::query_scalar::<_, i64>("SELECT 1 FROM `github_link` WHERE `account` = ?")
            .bind(&name)
            .fetch_optional(&self.admin)
            .await
            .ok()
            .flatten()
            .is_some()
            || sqlx::query_scalar::<_, i64>("SELECT 1 FROM `oidc_link` WHERE `account` = ?")
                .bind(&name)
                .fetch_optional(&self.admin)
                .await
                .ok()
                .flatten()
                .is_some();
        let passwordless = linked && password.is_empty();
        if !passwordless && self.verify_password(&name, password, now).await.is_err() {
            return Outcome::error(INVALID_PARAMS, "That password is wrong.");
        }
        self.delete_account_data(&name, "Your account was deleted. Thanks for playing.").await;
        self.record_audit(&name, "user.delete.self", Some(&name), None, None).await;
        Outcome::Result(Value::Bool(true))
    }

    // -------------------------------------------------------------------------
    // Access RPCs (17)
    // -------------------------------------------------------------------------

    async fn rpc_admin_audit(&self, caller: &Caller, params: &[Value]) -> Outcome {
        if let Err(o) = self.require_staff(caller, 1).await {
            return o;
        }
        let actor_f = p_opt_str(params, 0);
        let action_f = p_opt_str(params, 1);
        let target_f = p_opt_str(params, 2);
        let before = params.get(3).and_then(Value::as_i64).unwrap_or(0);
        let rows = sqlx::query(
            "SELECT `id`, `at`, `actor`, `action`, `target`, `detail`, `reason` \
             FROM `audit_entry` ORDER BY `id` DESC LIMIT 200",
        )
        .fetch_all(&self.admin)
        .await
        .unwrap_or_default();
        let mut out = Vec::new();
        for r in rows {
            let id: i64 = r.try_get(0).unwrap_or(0);
            if before > 0 && id >= before {
                continue;
            }
            let actor: String = r.try_get(2).unwrap_or_default();
            let action: String = r.try_get(3).unwrap_or_default();
            let target: Option<String> = r.try_get(4).ok();
            if let Some(a) = &actor_f {
                if !actor.eq_ignore_ascii_case(a) {
                    continue;
                }
            }
            if let Some(act) = &action_f {
                if !action.starts_with(act.as_str()) {
                    continue;
                }
            }
            if let Some(t) = &target_f {
                if target.as_deref().is_none_or(|v| !v.eq_ignore_ascii_case(t)) {
                    continue;
                }
            }
            out.push(json!({
                "id": id,
                "at": r.try_get::<i64, _>(1).unwrap_or(0),
                "actor": actor,
                "action": action,
                "target": target,
                "detail": r.try_get::<Option<String>, _>(5).ok().flatten(),
                "reason": r.try_get::<Option<String>, _>(6).ok().flatten(),
            }));
            if out.len() >= 100 {
                break;
            }
        }
        Outcome::Result(Value::Array(out))
    }

    async fn rpc_admin_access(&self, caller: &Caller) -> Outcome {
        if let Err(o) = self.require_staff(caller, 2).await {
            return o;
        }
        let allowlist = self.list_allow_entries().await;
        let invites = self.list_invites().await;
        let requests = self.list_access_requests().await;
        Outcome::Result(json!({
            "mode": self.current_access_mode().await,
            "accounts": self.config.accounts,
            "mail": self.config.mail_configured,
            "notice": self.current_notice().await,
            "owner": self.config.owner,
            "allowlist": allowlist,
            "invites": invites,
            "requests": requests,
            "github": self.config.github_client_id.is_some() && self.config.github_client_secret.is_some(),
            "githubRepo": self.config.github_repo,
            "githubPeople": 0,
            "githubSyncedAt": 0,
            "githubProblem": Value::Null,
            "oidc": self.config.oidc_issuer.is_some() && self.config.oidc_client_id.is_some(),
            "oidcName": self.config.oidc_name,
            "oidcIssuer": self.config.oidc_issuer.clone().unwrap_or_default(),
            "oidcOnly": self.config.oidc_only,
        }))
    }

    async fn rpc_admin_access_preview(&self, caller: &Caller, params: &[Value]) -> Outcome {
        if let Err(o) = self.require_staff(caller, 2).await {
            return o;
        }
        let mode = p_str(params, 0).trim().to_lowercase();
        if mode != "open" && mode != "allowlist" {
            return Outcome::error(INVALID_PARAMS, "mode must be open or allowlist");
        }
        let outsiders = self.mode_outsiders(&mode).await;
        Outcome::Result(json!(outsiders))
    }

    async fn rpc_admin_set_access_mode(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let actor = match self.require_staff(caller, 2).await {
            Ok(a) => a,
            Err(o) => return o,
        };
        let mode = p_str(params, 0).trim().to_lowercase();
        let reason = p_str(params, 1).trim();
        if mode != "open" && mode != "allowlist" {
            return Outcome::error(INVALID_PARAMS, "mode must be open or allowlist");
        }
        if reason.is_empty() {
            return Outcome::error(INVALID_PARAMS, "reason is required");
        }
        if mode == "allowlist" && !self.config.accounts {
            return Outcome::error(INVALID_PARAMS, "An allowlist needs accounts (XMAGE_AUTH=true)");
        }
        let outsiders = self.mode_outsiders(&mode).await;
        self.set_setting_raw("access.mode", &mode, &actor).await;
        self.live.lock().unwrap().access_mode = Some(mode.clone());
        self.record_audit(&actor, "access.mode", None, Some(&mode), Some(reason)).await;
        for u in &outsiders {
            self.evict_user(u, 4000, "Server switched to allowlist mode");
        }
        Outcome::Result(json!(outsiders))
    }

    async fn rpc_admin_allow_add(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let actor = match self.require_staff(caller, 2).await {
            Ok(a) => a,
            Err(o) => return o,
        };
        let target = p_str(params, 0).trim();
        let note = p_str(params, 1).trim();
        if target.is_empty() {
            return Outcome::error(INVALID_PARAMS, "nameOrEmail is required");
        }
        let (name, email) =
            if target.contains('@') { (None, Some(target.to_lowercase())) } else { (Some(target.to_string()), None) };
        let now = now_ms();
        let res = sqlx::query(
            "INSERT INTO `allow_entry` (`name`, `email`, `note`, `addedBy`, `addedAt`) VALUES (?, ?, ?, ?, ?)",
        )
        .bind(&name)
        .bind(&email)
        .bind(note)
        .bind(&actor)
        .bind(now)
        .execute(&self.admin)
        .await;
        let id = res.map(|r| r.last_insert_rowid()).unwrap_or(0);
        self.record_audit(&actor, "access.allow", Some(target), Some(note), None).await;
        Outcome::Result(json!({
            "id": id,
            "name": name,
            "email": email,
            "note": note,
            "addedBy": actor,
            "addedAt": now,
        }))
    }

    async fn rpc_admin_allow_remove_preview(&self, caller: &Caller, params: &[Value]) -> Outcome {
        if let Err(o) = self.require_staff(caller, 2).await {
            return o;
        }
        let id = params.first().and_then(Value::as_i64).unwrap_or(0);
        let outsiders = self.entry_outsiders(id).await;
        Outcome::Result(json!(outsiders))
    }

    async fn rpc_admin_allow_remove(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let actor = match self.require_staff(caller, 2).await {
            Ok(a) => a,
            Err(o) => return o,
        };
        let id = params.first().and_then(Value::as_i64).unwrap_or(0);
        let reason = p_str(params, 1).trim();
        if reason.is_empty() {
            return Outcome::error(INVALID_PARAMS, "reason is required");
        }
        let outsiders = self.entry_outsiders(id).await;
        let _ = sqlx::query("DELETE FROM `allow_entry` WHERE `id` = ?").bind(id).execute(&self.admin).await;
        self.record_audit(&actor, "access.disallow", Some(&id.to_string()), None, Some(reason)).await;
        for u in &outsiders {
            self.evict_user(u, 4000, "Removed from allowlist");
        }
        Outcome::Result(json!(outsiders))
    }

    async fn rpc_admin_invite_create(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let actor = match self.require_staff(caller, 2).await {
            Ok(a) => a,
            Err(o) => return o,
        };
        let note = p_str(params, 0).trim();
        let max_uses = params.get(1).and_then(Value::as_i64).unwrap_or(1).clamp(1, 100);
        let days = params.get(2).and_then(Value::as_i64).unwrap_or(7).clamp(1, 90);
        let now = now_ms();
        let expires_at = now + days * 24 * 60 * 60 * 1000;
        let code = random_hex(8);
        let _ = sqlx::query(
            "INSERT INTO `invite` (`code`, `note`, `createdBy`, `createdAt`, `expiresAt`, `maxUses`, `uses`, `revoked`, `usedBy`) \
             VALUES (?, ?, ?, ?, ?, ?, 0, 0, '')",
        )
        .bind(&code)
        .bind(note)
        .bind(&actor)
        .bind(now)
        .bind(expires_at)
        .bind(max_uses)
        .execute(&self.admin)
        .await;
        self.record_audit(&actor, "access.invite.create", Some(&code), Some(note), None).await;
        Outcome::Result(json!({
            "code": code,
            "note": note,
            "createdBy": actor,
            "createdAt": now,
            "expiresAt": expires_at,
            "maxUses": max_uses,
            "uses": 0,
            "revoked": false,
            "usedBy": "",
        }))
    }

    async fn rpc_admin_invite_revoke(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let actor = match self.require_staff(caller, 2).await {
            Ok(a) => a,
            Err(o) => return o,
        };
        let code = p_str(params, 0).trim();
        let changed = sqlx::query("UPDATE `invite` SET `revoked` = 1 WHERE `code` = ? AND `revoked` = 0")
            .bind(code)
            .execute(&self.admin)
            .await
            .map(|r| r.rows_affected() > 0)
            .unwrap_or(false);
        if changed {
            self.record_audit(&actor, "access.invite.revoke", Some(code), None, None).await;
        }
        Outcome::Result(Value::Bool(changed))
    }

    async fn rpc_admin_access_decide(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let actor = match self.require_staff(caller, 2).await {
            Ok(a) => a,
            Err(o) => return o,
        };
        let req_id = params.first().and_then(Value::as_i64).unwrap_or(0);
        let approve = params.get(1).and_then(Value::as_bool).unwrap_or(false);
        let row = sqlx::query(
            "SELECT `id`, `name`, `email`, `note`, `createdAt`, `status` FROM `access_request` WHERE `id` = ?",
        )
        .bind(req_id)
        .fetch_optional(&self.admin)
        .await
        .ok()
        .flatten();
        let Some(row) = row else {
            return Outcome::Result(Value::Null);
        };
        let status: String = row.try_get(5).unwrap_or_default();
        if status != "open" {
            return Outcome::Result(Value::Null);
        }
        let name: String = row.try_get(1).unwrap_or_default();
        let email: String = row.try_get(2).unwrap_or_default();
        let note: String = row.try_get(3).unwrap_or_default();
        let created_at: i64 = row.try_get(4).unwrap_or(0);
        let now = now_ms();
        let new_status = if approve { "approved" } else { "declined" };
        let _ =
            sqlx::query("UPDATE `access_request` SET `status` = ?, `decidedBy` = ?, `decidedAt` = ? WHERE `id` = ?")
                .bind(new_status)
                .bind(&actor)
                .bind(now)
                .bind(req_id)
                .execute(&self.admin)
                .await;
        if approve && !email.is_empty() {
            let _ = sqlx::query(
                "INSERT INTO `allow_entry` (`name`, `email`, `note`, `addedBy`, `addedAt`) VALUES (?, ?, ?, ?, ?)",
            )
            .bind(if name.is_empty() { None } else { Some(&name) })
            .bind(&email)
            .bind("access request approved")
            .bind(&actor)
            .bind(now)
            .execute(&self.admin)
            .await;
        }
        self.record_audit(&actor, &format!("access.request.{new_status}"), Some(&email), None, None).await;
        Outcome::Result(json!({
            "id": req_id,
            "name": name,
            "email": email,
            "note": note,
            "createdAt": created_at,
            "status": new_status,
            "decidedBy": actor,
            "decidedAt": now,
        }))
    }

    async fn rpc_admin_set_notice(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let actor = match self.require_staff(caller, 2).await {
            Ok(a) => a,
            Err(o) => return o,
        };
        let notice = p_str(params, 0).trim();
        if notice.chars().count() > MAX_NOTICE_CHARS {
            return Outcome::error(INVALID_PARAMS, format!("Notice is at most {MAX_NOTICE_CHARS} characters"));
        }
        self.set_setting_raw("access.notice", notice, &actor).await;
        self.live.lock().unwrap().notice = Some(notice.to_string());
        self.record_audit(&actor, "access.notice", None, Some(notice), None).await;
        Outcome::Result(Value::Bool(true))
    }

    async fn rpc_invite_check(&self, params: &[Value]) -> Outcome {
        let code = p_str(params, 0).trim();
        let row = sqlx::query("SELECT `expiresAt`, `maxUses`, `uses`, `revoked` FROM `invite` WHERE `code` = ?")
            .bind(code)
            .fetch_optional(&self.admin)
            .await
            .ok()
            .flatten();
        let Some(row) = row else {
            return Outcome::Result(json!({"valid": false, "reason": "Invite not found", "expiresAt": 0}));
        };
        let expires_at: i64 = row.try_get(0).unwrap_or(0);
        let max_uses: i64 = row.try_get(1).unwrap_or(0);
        let uses: i64 = row.try_get(2).unwrap_or(0);
        let revoked: bool = row.try_get(3).unwrap_or(false);
        if revoked {
            return Outcome::Result(
                json!({"valid": false, "reason": "This invite was revoked", "expiresAt": expires_at}),
            );
        }
        if expires_at > 0 && expires_at < now_ms() {
            return Outcome::Result(
                json!({"valid": false, "reason": "This invite has expired", "expiresAt": expires_at}),
            );
        }
        if uses >= max_uses {
            return Outcome::Result(
                json!({"valid": false, "reason": "This invite has already been used", "expiresAt": expires_at}),
            );
        }
        Outcome::Result(json!({"valid": true, "reason": Value::Null, "expiresAt": expires_at}))
    }

    fn rpc_github_start(&self) -> Outcome {
        if self.config.passwords_off || self.config.oidc_only {
            return Outcome::error(NOT_AUTHORIZED, "GitHub sign-in is disabled");
        }
        let Some(client_id) = &self.config.github_client_id else {
            return Outcome::error(INVALID_PARAMS, "GitHub sign-in is not configured");
        };
        let state = random_hex(16);
        self.live.lock().unwrap().oauth_states.insert(
            state.clone(),
            OAuthState {
                provider: "github".into(),
                created_at: now_ms(),
                verified_id: None,
                verified_login: None,
                verified_email: None,
            },
        );
        let url = format!(
            "https://github.com/login/oauth/authorize?client_id={}&scope=read:user%20user:email&state={}",
            url_encode(client_id),
            state
        );
        Outcome::Result(Value::String(url))
    }

    async fn rpc_github_finish(&self, params: &[Value]) -> Outcome {
        let state = p_str(params, 0).trim();
        let code = p_str(params, 1).trim();
        let chosen_name = p_opt_str(params, 2);
        let Some(client_id) = &self.config.github_client_id else {
            return Outcome::error(INVALID_PARAMS, "GitHub sign-in is not configured");
        };
        let Some(client_secret) = &self.config.github_client_secret else {
            return Outcome::error(INVALID_PARAMS, "GitHub sign-in is not configured");
        };
        let has_state = self
            .live
            .lock()
            .unwrap()
            .oauth_states
            .get(state)
            .is_some_and(|s| s.provider == "github" && now_ms() - s.created_at < CODE_TTL_MS);
        if !has_state {
            return Outcome::error(INVALID_PARAMS, "GitHub sign-in session expired. Try again.");
        }
        // Exchange code with GitHub API
        let client = reqwest::Client::new();
        let tok_res = client
            .post("https://github.com/login/oauth/access_token")
            .header("Accept", "application/json")
            .header("Content-Type", "application/x-www-form-urlencoded")
            .body(format!(
                "client_id={}&client_secret={}&code={}",
                url_encode(client_id),
                url_encode(client_secret),
                url_encode(code)
            ))
            .send()
            .await;
        let Ok(resp) = tok_res else {
            return Outcome::error(INTERNAL_ERROR, "Could not reach GitHub");
        };
        let tok_text = resp.text().await.unwrap_or_default();
        let tok_json: Value = serde_json::from_str(&tok_text).unwrap_or(Value::Null);
        let Some(access_token) = tok_json.get("access_token").and_then(Value::as_str) else {
            return Outcome::error(INVALID_PARAMS, "GitHub authorization code rejected");
        };
        let user_res = client
            .get("https://api.github.com/user")
            .header("User-Agent", "playmat-gateway")
            .bearer_auth(access_token)
            .send()
            .await;
        let Ok(uresp) = user_res else {
            return Outcome::error(INTERNAL_ERROR, "Could not fetch GitHub profile");
        };
        let profile_text = uresp.text().await.unwrap_or_default();
        let profile: Value = serde_json::from_str(&profile_text).unwrap_or(Value::Null);
        let gh_id = profile.get("id").and_then(Value::as_i64).unwrap_or(0);
        let login = profile.get("login").and_then(Value::as_str).unwrap_or("").to_string();
        let email = profile.get("email").and_then(Value::as_str).unwrap_or("").to_string();
        if gh_id == 0 || login.is_empty() {
            return Outcome::error(INVALID_PARAMS, "GitHub profile incomplete");
        }
        self.finish_external_link("github", gh_id, &login, &email, chosen_name.as_deref()).await
    }

    fn rpc_oidc_start(&self) -> Outcome {
        let (Some(issuer), Some(client_id)) = (&self.config.oidc_issuer, &self.config.oidc_client_id) else {
            return Outcome::error(INVALID_PARAMS, "OIDC sign-in is not configured");
        };
        let state = random_hex(16);
        self.live.lock().unwrap().oauth_states.insert(
            state.clone(),
            OAuthState {
                provider: "oidc".into(),
                created_at: now_ms(),
                verified_id: None,
                verified_login: None,
                verified_email: None,
            },
        );
        let redirect = format!("{}/auth/oidc", self.config.public_url.trim_end_matches('/'));
        let url = format!(
            "{}/authorize?client_id={}&response_type=code&scope=openid%20profile%20email&redirect_uri={}&state={}",
            issuer.trim_end_matches('/'),
            url_encode(client_id),
            url_encode(&redirect),
            state
        );
        Outcome::Result(Value::String(url))
    }

    async fn rpc_oidc_finish(&self, params: &[Value]) -> Outcome {
        let state = p_str(params, 0).trim();
        let _code = p_str(params, 1).trim();
        let chosen_name = p_opt_str(params, 2);
        let has_state = self
            .live
            .lock()
            .unwrap()
            .oauth_states
            .get(state)
            .is_some_and(|s| s.provider == "oidc" && now_ms() - s.created_at < CODE_TTL_MS);
        if !has_state {
            return Outcome::error(INVALID_PARAMS, "OIDC sign-in session expired. Try again.");
        }
        let cached = {
            let live = self.live.lock().unwrap();
            live.oauth_states.get(state).and_then(|s| {
                s.verified_id.clone().map(|id| {
                    (id, s.verified_login.clone().unwrap_or_default(), s.verified_email.clone().unwrap_or_default())
                })
            })
        };
        let Some((sub, display, email)) = cached else {
            return Outcome::error(INVALID_PARAMS, "OIDC token exchange requires configured discovery endpoint");
        };
        self.finish_external_link("oidc", 0, &display, &email, chosen_name.as_deref().or(Some(&sub))).await
    }

    async fn finish_external_link(
        &self,
        provider: &str,
        gh_id: i64,
        login: &str,
        email: &str,
        chosen_name: Option<&str>,
    ) -> Outcome {
        let existing: Option<String> = if provider == "github" {
            sqlx::query_scalar("SELECT `account` FROM `github_link` WHERE `githubId` = ?")
                .bind(gh_id)
                .fetch_optional(&self.admin)
                .await
                .ok()
                .flatten()
        } else {
            sqlx::query_scalar("SELECT `account` FROM `oidc_link` WHERE `sub` = ?")
                .bind(login)
                .fetch_optional(&self.admin)
                .await
                .ok()
                .flatten()
        };
        let account = if let Some(acc) = existing {
            acc
        } else if let Some(name) = chosen_name.filter(|s| !s.trim().is_empty()) {
            let name = name.trim().to_string();
            let salt = random_bytes(16);
            let pw = random_hex(16);
            let digest = shiro_hash(&pw, &salt, SHIRO_ITERATIONS);
            let mail = if email.is_empty() { format!("{name}@oauth.local") } else { email.to_string() };
            let _ = sqlx::query(
                "INSERT OR IGNORE INTO authorized_user (name, password, salt, hashAlgorithm, hashIterations, email, active) \
                 VALUES (?, ?, ?, 'SHA-256', ?, ?, 1)",
            )
            .bind(&name)
            .bind(base64_encode(&digest))
            .bind(base64_encode(&salt))
            .bind(SHIRO_ITERATIONS)
            .bind(&mail)
            .execute(&self.accounts)
            .await;
            if provider == "github" {
                let _ = sqlx::query(
                    "INSERT OR REPLACE INTO `github_link` (`githubId`, `login`, `account`, `linkedAt`) VALUES (?, ?, ?, ?)",
                )
                .bind(gh_id)
                .bind(login)
                .bind(&name)
                .bind(now_ms())
                .execute(&self.admin)
                .await;
            } else {
                let _ = sqlx::query(
                    "INSERT OR REPLACE INTO `oidc_link` (`sub`, `displayName`, `email`, `account`, `linkedAt`) VALUES (?, ?, ?, ?, ?)",
                )
                .bind(login)
                .bind(login)
                .bind(email)
                .bind(&name)
                .bind(now_ms())
                .execute(&self.admin)
                .await;
            }
            name
        } else {
            return Outcome::Result(json!({"suggestedName": login}));
        };
        let raw_token = random_hex(32);
        let hash = sha256_hex(raw_token.as_bytes());
        let _ = sqlx::query("INSERT INTO remembered_login (tokenHash, name, lastUsed) VALUES (?, ?, ?)")
            .bind(&hash)
            .bind(&account)
            .bind(now_ms())
            .execute(&self.accounts)
            .await;
        Outcome::Result(json!({
            "userName": account,
            "rememberToken": raw_token,
        }))
    }

    async fn rpc_access_request(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let name = p_str(params, 0).trim();
        let email = p_str(params, 1).trim();
        let note = p_str(params, 2).trim();
        if email.is_empty() || !email.contains('@') {
            return Outcome::error(INVALID_PARAMS, "A valid email address is required");
        }
        let now = now_ms();
        if !self.take_rate_slot(&format!("access_req:{}", caller.ip), now, REGISTER_PER_HOUR) {
            return Outcome::error(RATE_LIMITED, "Too many requests from this address");
        }
        let _ = sqlx::query(
            "INSERT INTO `access_request` (`name`, `email`, `note`, `createdAt`, `status`) VALUES (?, ?, ?, ?, 'open')",
        )
        .bind(name)
        .bind(email)
        .bind(note)
        .bind(now)
        .execute(&self.admin)
        .await;
        Outcome::Result(Value::Bool(true))
    }

    // -------------------------------------------------------------------------
    // Staff RPCs (4)
    // -------------------------------------------------------------------------

    async fn rpc_staff_me(&self, caller: &Caller) -> Outcome {
        match self.staff_role_of(caller).await {
            Some((role, actor)) => Outcome::Result(json!({"role": role, "actor": actor})),
            None => Outcome::Result(json!({"role": Value::Null, "actor": Value::Null})),
        }
    }

    async fn rpc_admin_staff(&self, caller: &Caller) -> Outcome {
        if let Err(o) = self.require_staff(caller, 3).await {
            return o;
        }
        let rows = sqlx::query("SELECT `name`, `role`, `grantedBy`, `grantedAt` FROM `admin_staff` ORDER BY `name`")
            .fetch_all(&self.admin)
            .await
            .unwrap_or_default();
        let members: Vec<Value> = rows
            .iter()
            .map(|r| {
                json!({
                    "name": r.try_get::<String, _>(0).unwrap_or_default(),
                    "role": r.try_get::<String, _>(1).unwrap_or_default(),
                    "grantedBy": r.try_get::<String, _>(2).unwrap_or_default(),
                    "grantedAt": r.try_get::<i64, _>(3).unwrap_or(0),
                })
            })
            .collect();
        Outcome::Result(json!({
            "owner": self.config.owner,
            "members": members,
            "accounts": self.config.accounts,
        }))
    }

    async fn rpc_admin_staff_grant(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let actor = match self.require_staff(caller, 3).await {
            Ok(a) => a,
            Err(o) => return o,
        };
        let target = p_str(params, 0).trim();
        let role = p_str(params, 1).trim().to_lowercase();
        let reason = p_opt_str(params, 2);
        if !matches!(role.as_str(), "moderator" | "admin" | "owner") {
            return Outcome::error(INVALID_PARAMS, "The role is moderator, admin or owner");
        }
        if !self.config.accounts {
            return Outcome::error(INVALID_PARAMS, "Staff roles need accounts (XMAGE_AUTH=true)");
        }
        let Some(canonical) = sqlx::query_scalar::<_, String>("SELECT name FROM authorized_user WHERE name = ?")
            .bind(target)
            .fetch_optional(&self.accounts)
            .await
            .ok()
            .flatten()
        else {
            return Outcome::error(INVALID_PARAMS, format!("There is no account named {target}"));
        };
        if !self.config.owner.is_empty() && canonical.eq_ignore_ascii_case(&self.config.owner) {
            return Outcome::error(
                INVALID_PARAMS,
                format!("{canonical} is the server's owner (XMAGE_OWNER); that role can't be changed here"),
            );
        }
        let now = now_ms();
        let _ = sqlx::query(
            "INSERT OR REPLACE INTO `admin_staff` (`key`, `name`, `role`, `grantedBy`, `grantedAt`) VALUES (?, ?, ?, ?, ?)",
        )
        .bind(canonical.to_lowercase())
        .bind(&canonical)
        .bind(&role)
        .bind(&actor)
        .bind(now)
        .execute(&self.admin)
        .await;
        self.record_audit(&actor, "staff.grant", Some(&canonical), Some(&role), reason.as_deref()).await;
        Outcome::Result(json!({
            "name": canonical,
            "role": role,
            "grantedBy": actor,
            "grantedAt": now,
        }))
    }

    async fn rpc_admin_staff_revoke(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let actor = match self.require_staff(caller, 3).await {
            Ok(a) => a,
            Err(o) => return o,
        };
        let target = p_str(params, 0).trim();
        let reason = p_opt_str(params, 1);
        if !self.config.owner.is_empty() && target.eq_ignore_ascii_case(&self.config.owner) {
            return Outcome::error(
                INVALID_PARAMS,
                format!("{target} is the server's owner (XMAGE_OWNER); that role can't be changed here"),
            );
        }
        let changed = sqlx::query("DELETE FROM `admin_staff` WHERE `key` = ?")
            .bind(target.to_lowercase())
            .execute(&self.admin)
            .await
            .map(|r| r.rows_affected() > 0)
            .unwrap_or(false);
        if changed {
            self.record_audit(&actor, "staff.revoke", Some(target), None, reason.as_deref()).await;
        }
        Outcome::Result(Value::Bool(changed))
    }

    // -------------------------------------------------------------------------
    // Accounts RPCs (9)
    // -------------------------------------------------------------------------

    async fn rpc_admin_accounts(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let Some((role, _)) = self.staff_role_of(caller).await else {
            return Outcome::error(NOT_AUTHORIZED, "Staff only");
        };
        let is_admin = matches!(role, "admin" | "owner");
        let search = p_str(params, 0).trim().to_lowercase();
        let offset = params.get(1).and_then(Value::as_i64).unwrap_or(0).max(0);
        let pattern = format!("%{search}%");
        let total: i64 = if search.is_empty() {
            sqlx::query_scalar("SELECT COUNT(*) FROM authorized_user").fetch_one(&self.accounts).await.unwrap_or(0)
        } else {
            sqlx::query_scalar("SELECT COUNT(*) FROM authorized_user WHERE LOWER(name) LIKE ? OR LOWER(email) LIKE ?")
                .bind(&pattern)
                .bind(&pattern)
                .fetch_one(&self.accounts)
                .await
                .unwrap_or(0)
        };
        let rows = if search.is_empty() {
            sqlx::query(
                "SELECT name, email, active, lockedUntil, chatLockedUntil, lastConnection \
                 FROM authorized_user ORDER BY name LIMIT 50 OFFSET ?",
            )
            .bind(offset)
            .fetch_all(&self.accounts)
            .await
            .unwrap_or_default()
        } else {
            sqlx::query(
                "SELECT name, email, active, lockedUntil, chatLockedUntil, lastConnection \
                 FROM authorized_user WHERE LOWER(name) LIKE ? OR LOWER(email) LIKE ? \
                 ORDER BY name LIMIT 50 OFFSET ?",
            )
            .bind(&pattern)
            .bind(&pattern)
            .bind(offset)
            .fetch_all(&self.accounts)
            .await
            .unwrap_or_default()
        };
        let mut accounts = Vec::with_capacity(rows.len());
        for r in rows {
            accounts.push(self.account_row_json(&r, is_admin).await);
        }
        Outcome::Result(json!({
            "total": total,
            "offset": offset,
            "accounts": accounts,
        }))
    }

    async fn rpc_admin_account(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let Some((role, _)) = self.staff_role_of(caller).await else {
            return Outcome::error(NOT_AUTHORIZED, "Staff only");
        };
        let is_admin = matches!(role, "admin" | "owner");
        let target = p_str(params, 0).trim();
        let row = sqlx::query(
            "SELECT name, email, active, lockedUntil, chatLockedUntil, lastConnection \
             FROM authorized_user WHERE name = ?",
        )
        .bind(target)
        .fetch_optional(&self.accounts)
        .await
        .ok()
        .flatten();
        let Some(row) = row else {
            return Outcome::error(INVALID_PARAMS, format!("There is no account named {target}"));
        };
        let name: String = row.try_get(0).unwrap_or_default();
        let account_json = self.account_row_json(&row, is_admin).await;
        let sessions: Vec<Value> = self
            .online_sessions()
            .into_iter()
            .filter(|s| s.user_name.eq_ignore_ascii_case(&name))
            .map(|s| {
                json!({
                    "sessionId": s.session_id,
                    "host": if is_admin { Value::String(s.ip) } else { Value::Null },
                    "connectedAt": s.connected_at,
                    "lastActivity": s.last_activity,
                    "state": s.state,
                    "playing": s.playing,
                })
            })
            .collect();
        let decks: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM `web_deck` WHERE `owner` = ? AND `deleted` = 0")
            .bind(name.to_lowercase())
            .fetch_one(&self.decks)
            .await
            .unwrap_or(0);
        let github_login: Option<String> = sqlx::query_scalar("SELECT `login` FROM `github_link` WHERE `account` = ?")
            .bind(&name)
            .fetch_optional(&self.admin)
            .await
            .ok()
            .flatten();
        let oidc_name: Option<String> =
            sqlx::query_scalar("SELECT COALESCE(`displayName`, `sub`) FROM `oidc_link` WHERE `account` = ?")
                .bind(&name)
                .fetch_optional(&self.admin)
                .await
                .ok()
                .flatten();
        let reports = self.reports_involving(&name, 50).await;
        let feedback = self.feedback_from(&name, 50).await;
        let audit = self.audit_for(&name, 50).await;
        Outcome::Result(json!({
            "account": account_json,
            "sessions": sessions,
            "matches": 0,
            "matchesQuit": 0,
            "tourneys": 0,
            "rating": 0,
            "decks": decks,
            "githubLogin": github_login,
            "oidcName": oidc_name,
            "reports": reports,
            "feedback": feedback,
            "audit": audit,
        }))
    }

    async fn rpc_admin_reset_code(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let actor = match self.require_staff(caller, 2).await {
            Ok(a) => a,
            Err(o) => return o,
        };
        let target = p_str(params, 0).trim();
        let reason = p_opt_str(params, 1);
        let row = sqlx::query("SELECT name, email FROM authorized_user WHERE name = ?")
            .bind(target)
            .fetch_optional(&self.accounts)
            .await
            .ok()
            .flatten();
        let Some(row) = row else {
            return Outcome::error(INVALID_PARAMS, format!("There is no account named {target}"));
        };
        let name: String = row.try_get(0).unwrap_or_default();
        let email: String = row.try_get(1).unwrap_or_default();
        let code = random_six_digits();
        let expires_at = now_ms() + CODE_TTL_MS;
        self.live
            .lock()
            .unwrap()
            .reset_codes
            .insert(email.to_lowercase(), CodeEntry { code: code.clone(), email: name.clone(), expires_at, tries: 0 });
        self.record_audit(&actor, "user.resetcode", Some(&name), Some("shown"), reason.as_deref()).await;
        Outcome::Result(json!({
            "code": code,
            "email": email,
            "expiresAt": expires_at,
            "emailed": false,
        }))
    }

    async fn rpc_admin_account_export(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let actor = match self.require_staff(caller, 2).await {
            Ok(a) => a,
            Err(o) => return o,
        };
        let target = p_str(params, 0).trim();
        let exists: Option<String> = sqlx::query_scalar("SELECT name FROM authorized_user WHERE name = ?")
            .bind(target)
            .fetch_optional(&self.accounts)
            .await
            .ok()
            .flatten();
        let Some(name) = exists else {
            return Outcome::error(INVALID_PARAMS, format!("There is no account named {target}"));
        };
        let json_str = self.export_account_json(&name).await;
        self.record_audit(&actor, "user.export", Some(&name), None, None).await;
        Outcome::Result(Value::String(json_str))
    }

    async fn rpc_admin_delete_account(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let actor = match self.require_staff(caller, 2).await {
            Ok(a) => a,
            Err(o) => return o,
        };
        let target = p_str(params, 0).trim();
        let reason = p_str(params, 1).trim();
        if reason.is_empty() {
            return Outcome::error(INVALID_PARAMS, "Say why the account is deleted; it goes in the audit log");
        }
        let exists: Option<String> = sqlx::query_scalar("SELECT name FROM authorized_user WHERE name = ?")
            .bind(target)
            .fetch_optional(&self.accounts)
            .await
            .ok()
            .flatten();
        let Some(name) = exists else {
            return Outcome::error(INVALID_PARAMS, format!("There is no account named {target}"));
        };
        if !self.config.owner.is_empty() && name.eq_ignore_ascii_case(&self.config.owner) {
            return Outcome::error(INVALID_PARAMS, format!("{name} is the server's owner (XMAGE_OWNER)"));
        }
        self.delete_account_data(&name, "This account was deleted by the server's staff.").await;
        self.record_audit(&actor, "user.delete", Some(&name), None, Some(reason)).await;
        Outcome::Result(Value::Bool(true))
    }

    async fn rpc_admin_career(&self, caller: &Caller, params: &[Value]) -> Outcome {
        if let Err(o) = self.require_staff(caller, 1).await {
            return o;
        }
        let target = p_str(params, 0).trim();
        let key = target.to_lowercase();
        let Some(career) = self.career_pool() else {
            return Outcome::Result(Value::Null);
        };
        let profile_row = sqlx::query("SELECT xp, coins, starter FROM profile WHERE user = ?")
            .bind(&key)
            .fetch_optional(&career)
            .await;
        let (xp, level, coins, renown, collection) = match profile_row {
            Ok(Some(row)) => {
                let xp = row.try_get::<i64, _>(0).unwrap_or(0);
                let coins = row.try_get::<i64, _>(1).unwrap_or(0);
                let starter = row.try_get::<String, _>(2).unwrap_or_default();
                (
                    xp,
                    crate::career::xp_into_level(xp).0,
                    coins,
                    crate::career::renown_for(xp, 5000),
                    !starter.is_empty(),
                )
            }
            Ok(None) => return Outcome::Result(Value::Null),
            Err(_) => {
                let row = sqlx::query("SELECT xp, level, coins, renown FROM career_profile WHERE LOWER(player) = ?")
                    .bind(&key)
                    .fetch_optional(&career)
                    .await
                    .ok()
                    .flatten();
                let Some(row) = row else {
                    return Outcome::Result(Value::Null);
                };
                (
                    row.try_get::<i64, _>(0).unwrap_or(0),
                    row.try_get::<i64, _>(1).unwrap_or(1),
                    row.try_get::<i64, _>(2).unwrap_or(0),
                    row.try_get::<i64, _>(3).unwrap_or(0),
                    false,
                )
            }
        };
        let game_views: Vec<Value> = match sqlx::query(
            "SELECT game_key, COALESCE(kind, 'career'), xp, coins, COALESCE(reason, ''), at, COALESCE(revoked, 0), COALESCE(won, 0) \
             FROM progress_games WHERE user = ? ORDER BY at DESC LIMIT 50",
        )
        .bind(&key)
        .fetch_all(&career)
        .await
        {
            Ok(games) => games
                .iter()
                .map(|g| {
                    let reason = g.try_get::<String, _>(4).unwrap_or_default();
                    let at = g.try_get::<i64, _>(5).unwrap_or(0);
                    json!({
                        "gameKey": g.try_get::<String, _>(0).unwrap_or_default(),
                        "kind": g.try_get::<String, _>(1).unwrap_or_default(),
                        "xp": g.try_get::<i64, _>(2).unwrap_or(0),
                        "coins": g.try_get::<i64, _>(3).unwrap_or(0),
                        "reason": reason,
                        "why": reason,
                        "at": at,
                        "paidAt": at,
                        "revoked": g.try_get::<i64, _>(6).unwrap_or(0) != 0,
                        "won": g.try_get::<i64, _>(7).unwrap_or(0) != 0,
                    })
                })
                .collect(),
            Err(_) => sqlx::query(
                "SELECT game_key, kind, xp, coins, why, paid_at, revoked FROM career_games \
                 WHERE LOWER(player) = ? ORDER BY paid_at DESC LIMIT 50",
            )
            .bind(&key)
            .fetch_all(&career)
            .await
            .unwrap_or_default()
            .iter()
            .map(|g| {
                let reason = g.try_get::<String, _>(4).unwrap_or_default();
                let at = g.try_get::<i64, _>(5).unwrap_or(0);
                json!({
                    "gameKey": g.try_get::<String, _>(0).unwrap_or_default(),
                    "kind": g.try_get::<String, _>(1).unwrap_or_default(),
                    "xp": g.try_get::<i64, _>(2).unwrap_or(0),
                    "coins": g.try_get::<i64, _>(3).unwrap_or(0),
                    "reason": reason,
                    "why": reason,
                    "at": at,
                    "paidAt": at,
                    "revoked": g.try_get::<i64, _>(6).unwrap_or(0) != 0,
                })
            })
            .collect(),
        };
        Outcome::Result(json!({
            "player": target,
            "xp": xp,
            "level": level,
            "coins": coins,
            "renown": renown,
            "collection": collection,
            "games": game_views,
            "pairCaps": [],
        }))
    }

    async fn rpc_admin_career_revoke(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let actor = match self.require_staff(caller, 2).await {
            Ok(a) => a,
            Err(o) => return o,
        };
        let target = p_str(params, 0).trim();
        let key = target.to_lowercase();
        let game_key = p_str(params, 1).trim();
        let reason = p_str(params, 2).trim();
        if reason.is_empty() {
            return Outcome::error(INVALID_PARAMS, "Say why the payout is taken back");
        }
        let Some(career) = self.career_pool() else {
            return Outcome::Result(Value::Bool(false));
        };
        let revoked = match sqlx::query(
            "SELECT xp, coins FROM progress_games WHERE user = ? AND game_key = ? AND COALESCE(revoked, 0) = 0",
        )
        .bind(&key)
        .bind(game_key)
        .fetch_optional(&career)
        .await
        {
            Ok(Some(row)) => {
                let xp: i64 = row.try_get(0).unwrap_or(0);
                let coins: i64 = row.try_get(1).unwrap_or(0);
                let _ = sqlx::query("UPDATE progress_games SET revoked = 1 WHERE user = ? AND game_key = ?")
                    .bind(&key)
                    .bind(game_key)
                    .execute(&career)
                    .await;
                let _ = sqlx::query("UPDATE profile SET xp = MAX(0, xp - ?), coins = MAX(0, coins - ?) WHERE user = ?")
                    .bind(xp)
                    .bind(coins)
                    .bind(&key)
                    .execute(&career)
                    .await;
                true
            }
            Ok(None) => false,
            Err(_) => {
                let row = sqlx::query(
                    "SELECT xp, coins FROM career_games WHERE LOWER(player) = ? AND game_key = ? AND COALESCE(revoked, 0) = 0",
                )
                .bind(&key)
                .bind(game_key)
                .fetch_optional(&career)
                .await
                .ok()
                .flatten();
                let Some(row) = row else {
                    return Outcome::Result(Value::Bool(false));
                };
                let xp: i64 = row.try_get(0).unwrap_or(0);
                let coins: i64 = row.try_get(1).unwrap_or(0);
                let _ = sqlx::query("UPDATE career_games SET revoked = 1 WHERE LOWER(player) = ? AND game_key = ?")
                    .bind(&key)
                    .bind(game_key)
                    .execute(&career)
                    .await;
                let _ = sqlx::query(
                    "UPDATE career_profile SET xp = MAX(0, xp - ?), coins = MAX(0, coins - ?) WHERE LOWER(player) = ?",
                )
                .bind(xp)
                .bind(coins)
                .bind(&key)
                .execute(&career)
                .await;
                true
            }
        };
        if !revoked {
            return Outcome::Result(Value::Bool(false));
        }
        self.record_audit(&actor, "career.revoke", Some(target), Some(game_key), Some(reason)).await;
        Outcome::Result(Value::Bool(true))
    }

    async fn rpc_admin_feedback(&self, caller: &Caller, params: &[Value]) -> Outcome {
        if let Err(o) = self.require_staff(caller, 1).await {
            return o;
        }
        let status_f = p_opt_str(params, 0);
        let rows = if let Some(st) = status_f {
            sqlx::query(
                "SELECT `id`, `createdAt`, `userName`, `type`, `title`, `message`, `context`, `status`, `note`, `handledBy`, `handledAt` \
                 FROM `admin_feedback` WHERE `status` = ? ORDER BY `id` DESC LIMIT 200",
            )
            .bind(st)
            .fetch_all(&self.admin)
            .await
            .unwrap_or_default()
        } else {
            sqlx::query(
                "SELECT `id`, `createdAt`, `userName`, `type`, `title`, `message`, `context`, `status`, `note`, `handledBy`, `handledAt` \
                 FROM `admin_feedback` ORDER BY `id` DESC LIMIT 200",
            )
            .fetch_all(&self.admin)
            .await
            .unwrap_or_default()
        };
        let list: Vec<Value> = rows.iter().map(feedback_row_json).collect();
        Outcome::Result(Value::Array(list))
    }

    async fn rpc_admin_feedback_mark(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let actor = match self.require_staff(caller, 1).await {
            Ok(a) => a,
            Err(o) => return o,
        };
        let id = params.first().and_then(Value::as_i64).unwrap_or(0);
        let status = p_str(params, 1).trim();
        if !matches!(status, "new" | "seen" | "done") {
            return Outcome::error(INVALID_PARAMS, "status must be new, seen or done");
        }
        let note = p_opt_str(params, 2);
        let now = now_ms();
        let _ = sqlx::query(
            "UPDATE `admin_feedback` SET `status` = ?, `note` = COALESCE(?, `note`), `handledBy` = ?, `handledAt` = ? WHERE `id` = ?",
        )
        .bind(status)
        .bind(&note)
        .bind(&actor)
        .bind(now)
        .bind(id)
        .execute(&self.admin)
        .await;
        let row = sqlx::query(
            "SELECT `id`, `createdAt`, `userName`, `type`, `title`, `message`, `context`, `status`, `note`, `handledBy`, `handledAt` \
             FROM `admin_feedback` WHERE `id` = ?",
        )
        .bind(id)
        .fetch_optional(&self.admin)
        .await
        .ok()
        .flatten();
        let Some(row) = row else {
            return Outcome::error(INVALID_PARAMS, "Feedback entry not found");
        };
        self.record_audit(
            &actor,
            &format!("feedback.{status}"),
            Some(&format!("feedback {id}")),
            note.as_deref(),
            None,
        )
        .await;
        Outcome::Result(feedback_row_json(&row))
    }

    // -------------------------------------------------------------------------
    // Settings RPCs (5)
    // -------------------------------------------------------------------------

    async fn rpc_admin_settings(&self, caller: &Caller) -> Outcome {
        if let Err(o) = self.require_staff(caller, 2).await {
            return o;
        }
        Outcome::Result(self.build_settings_json().await)
    }

    async fn rpc_admin_set_setting(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let actor = match self.require_staff(caller, 2).await {
            Ok(a) => a,
            Err(o) => return o,
        };
        let name = p_str(params, 0).trim();
        let value = p_str(params, 1).trim();
        let reason = p_opt_str(params, 2);
        if name.starts_with("support.") {
            if let Err(o) = self.require_staff(caller, 3).await {
                return o;
            }
        }
        if name == "career" && self.config.career_env_off {
            return Outcome::error(INVALID_PARAMS, "Career is off in the server's environment (XMAGE_CAREER=off)");
        }
        if value.is_empty() {
            let _ = sqlx::query("DELETE FROM `admin_setting` WHERE `name` = ?").bind(name).execute(&self.admin).await;
            self.record_audit(&actor, &format!("setting.{name}"), None, Some("config"), reason.as_deref()).await;
        } else {
            self.set_setting_raw(name, value, &actor).await;
            self.record_audit(&actor, &format!("setting.{name}"), None, Some(value), reason.as_deref()).await;
        }
        Outcome::Result(self.build_settings_json().await)
    }

    async fn rpc_admin_maintenance(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let actor = match self.require_staff(caller, 3).await {
            Ok(a) => a,
            Err(o) => return o,
        };
        let minutes = params.first().and_then(Value::as_i64).unwrap_or(-1);
        let message = p_str(params, 1);
        let restart = params.get(2).and_then(Value::as_bool).unwrap_or(false);
        if let Err(err) = self.start_maintenance(minutes, message, restart, &actor).await {
            return Outcome::error(INVALID_PARAMS, err);
        }
        Outcome::Result(self.build_settings_json().await)
    }

    async fn rpc_admin_maintenance_cancel(&self, caller: &Caller) -> Outcome {
        let actor = match self.require_staff(caller, 3).await {
            Ok(a) => a,
            Err(o) => return o,
        };
        self.cancel_maintenance(&actor).await;
        Outcome::Result(self.build_settings_json().await)
    }

    async fn rpc_admin_discord_test(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let actor = match self.require_staff(caller, 2).await {
            Ok(a) => a,
            Err(o) => return o,
        };
        let channel = p_str(params, 0).trim();
        let webhook = match channel {
            "lobby" => self.config.discord_lobby_webhook.as_deref(),
            "staff" => self.config.discord_staff_webhook.as_deref().or(self.config.discord_lobby_webhook.as_deref()),
            _ => return Outcome::error(INVALID_PARAMS, "The channel is lobby or staff"),
        };
        let Some(url) = webhook else {
            return Outcome::error(INTERNAL_ERROR, format!("No webhook is set for the {channel} channel"));
        };
        let res = reqwest::Client::new()
            .post(url)
            .header("Content-Type", "application/json")
            .body(json!({"content": format!("Test from {actor} in /admin: this channel works.")}).to_string())
            .send()
            .await;
        match res {
            Ok(resp) => {
                let status = resp.status().as_u16();
                self.record_audit(&actor, "discord.test", Some(channel), Some(&format!("HTTP {status}")), None).await;
                let msg = if (200..300).contains(&status) {
                    format!("Posted: Discord answered {status}")
                } else {
                    format!("Discord refused it (HTTP {status}). Check the webhook address.")
                };
                Outcome::Result(Value::String(msg))
            }
            Err(e) => Outcome::error(INTERNAL_ERROR, format!("Discord can't be reached: {e}")),
        }
    }

    // -------------------------------------------------------------------------
    // Support RPCs (3: supportStatus, profileSetLook, profileLooks) & Webhooks
    // -------------------------------------------------------------------------

    async fn rpc_support_status(&self, caller: &Caller) -> Outcome {
        let viewer = if self.config.accounts { self.session_user(caller) } else { None };
        Outcome::Result(self.build_support_status(viewer.as_deref()).await)
    }

    async fn rpc_profile_set_look(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let (name, _) = match self.require_account(caller).await {
            Ok(v) => v,
            Err(o) => return o,
        };
        let Some(look) = params.first().and_then(Value::as_object) else {
            return Outcome::error(INVALID_PARAMS, "look object is required");
        };
        let get =
            |k: &str| look.get(k).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
        let sleeve = get("sleeve");
        let cloth = get("cloth");
        let avatar = get("avatar");
        let frame = get("frame");
        let title = get("title");
        let flair = get("flair");
        let pet = get("pet");
        let _ = sqlx::query(
            "INSERT OR REPLACE INTO looks (account, sleeve, cloth, avatar, frame, title, flair, pet, updated_at) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&name)
        .bind(&sleeve)
        .bind(&cloth)
        .bind(&avatar)
        .bind(&frame)
        .bind(&title)
        .bind(&flair)
        .bind(&pet)
        .bind(now_ms())
        .execute(&self.support)
        .await;
        Outcome::Result(json!({
            "name": name,
            "sleeve": sleeve,
            "cloth": cloth,
            "avatar": avatar,
            "frame": frame,
            "title": title,
            "flair": flair,
            "pet": pet,
        }))
    }

    async fn rpc_profile_looks(&self, caller: &Caller, params: &[Value]) -> Outcome {
        if self.session_user(caller).is_none() {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        }
        let Some(arr) = params.first().and_then(Value::as_array) else {
            return Outcome::error(INVALID_PARAMS, "names is a list of player names");
        };
        let mut out = Vec::new();
        for item in arr.iter().take(MAX_LOOKS) {
            let Some(name) = item.as_str().map(str::trim).filter(|s| !s.is_empty()) else {
                continue;
            };
            let row = sqlx::query(
                "SELECT account, sleeve, cloth, avatar, frame, title, flair, pet FROM looks WHERE account = ?",
            )
            .bind(name)
            .fetch_optional(&self.support)
            .await
            .ok()
            .flatten();
            let level: Option<i64> = if let Some(career) = self.career_pool() {
                let key = name.to_lowercase();
                match sqlx::query_scalar::<_, i64>("SELECT xp FROM profile WHERE user = ?")
                    .bind(&key)
                    .fetch_optional(&career)
                    .await
                {
                    Ok(opt_xp) => opt_xp.map(|xp| crate::career::xp_into_level(xp).0),
                    Err(_) => sqlx::query_scalar("SELECT level FROM career_profile WHERE LOWER(player) = ?")
                        .bind(&key)
                        .fetch_optional(&career)
                        .await
                        .ok()
                        .flatten(),
                }
            } else {
                None
            };
            if let Some(r) = row {
                let mut m = Map::new();
                m.insert("name".into(), json!(r.try_get::<String, _>(0).unwrap_or_else(|_| name.to_string())));
                m.insert("sleeve".into(), json!(r.try_get::<Option<String>, _>(1).ok().flatten()));
                m.insert("cloth".into(), json!(r.try_get::<Option<String>, _>(2).ok().flatten()));
                m.insert("avatar".into(), json!(r.try_get::<Option<String>, _>(3).ok().flatten()));
                m.insert("frame".into(), json!(r.try_get::<Option<String>, _>(4).ok().flatten()));
                m.insert("title".into(), json!(r.try_get::<Option<String>, _>(5).ok().flatten()));
                m.insert("flair".into(), json!(r.try_get::<Option<String>, _>(6).ok().flatten()));
                m.insert("pet".into(), json!(r.try_get::<Option<String>, _>(7).ok().flatten()));
                if let Some(lvl) = level {
                    m.insert("level".into(), json!(lvl));
                }
                out.push(Value::Object(m));
            } else if let Some(lvl) = level {
                out.push(json!({"name": name, "level": lvl}));
            }
        }
        Outcome::Result(Value::Array(out))
    }

    /// Public support goal & wall JSON for `GET /public/support.json`.
    pub async fn public_support_json(&self) -> Value {
        self.build_support_status(None).await
    }

    async fn build_support_status(&self, viewer: Option<&str>) -> Value {
        let goal_cents: i64 = self
            .setting_value("support.goalCents")
            .await
            .and_then(|v| v.parse().ok())
            .unwrap_or(DEFAULT_SUPPORT_GOAL_CENTS);
        let kofi_url = self.setting_value("support.kofiUrl").await.unwrap_or_default();
        let sponsors_url = self.setting_value("support.sponsorsUrl").await.unwrap_or_default();
        let costs = self.setting_value("support.costs").await.unwrap_or_else(|| DEFAULT_SUPPORT_COSTS.to_string());
        let month_start = current_utc_month_start_ms();
        let row = sqlx::query(
            "SELECT COALESCE(SUM(amount_cents), 0), COUNT(DISTINCT COALESCE(account, from_name, provider_id)) \
             FROM payments WHERE revoked = 0 AND received_at >= ?",
        )
        .bind(month_start)
        .fetch_one(&self.support)
        .await;
        let (raised_cents, supporters) = match row {
            Ok(r) => (r.try_get::<i64, _>(0).unwrap_or(0), r.try_get::<i64, _>(1).unwrap_or(0)),
            Err(_) => (0, 0),
        };
        let wall_rows = sqlx::query(
            "SELECT DISTINCT p.account FROM payments p \
             JOIN prefs pr ON pr.account = p.account \
             WHERE p.revoked = 0 AND p.account IS NOT NULL AND pr.wall = 1 \
             ORDER BY p.account",
        )
        .fetch_all(&self.support)
        .await
        .unwrap_or_default();
        let wall: Vec<String> = wall_rows.iter().filter_map(|r| r.try_get(0).ok()).collect();

        let mut obj = Map::new();
        obj.insert("goalCents".into(), json!(goal_cents));
        obj.insert("raisedCents".into(), json!(raised_cents));
        obj.insert("supporters".into(), json!(supporters));
        obj.insert("kofiUrl".into(), json!(kofi_url));
        obj.insert("sponsorsUrl".into(), json!(sponsors_url));
        obj.insert("costs".into(), json!(costs));
        obj.insert("wall".into(), json!(wall));
        if let Some(account) = viewer {
            let code: Option<String> = sqlx::query_scalar("SELECT code FROM codes WHERE account = ?")
                .bind(account)
                .fetch_optional(&self.support)
                .await
                .ok()
                .flatten();
            let perk_rows = sqlx::query("SELECT kind, item FROM perks WHERE account = ?")
                .bind(account)
                .fetch_all(&self.support)
                .await
                .unwrap_or_default();
            let perks: Vec<Value> = perk_rows
                .iter()
                .map(|r| json!({"kind": r.try_get::<String, _>(0).unwrap_or_default(), "item": r.try_get::<String, _>(1).unwrap_or_default()}))
                .collect();
            obj.insert("you".into(), json!({"code": code, "perks": perks}));
        }
        Value::Object(obj)
    }

    /// Handles `POST /hooks/kofi` (application/x-www-form-urlencoded `data={...}` or raw JSON).
    pub async fn handle_kofi_webhook(&self, body: &[u8]) -> (u16, Value) {
        if self.config.kofi_token.is_empty() {
            return (404, json!({"error": "this provider is not set up here"}));
        }
        let body_str = String::from_utf8_lossy(body);
        let payload_str = if let Some(rest) = body_str.strip_prefix("data=") {
            url_decode(rest.split('&').next().unwrap_or(rest))
        } else {
            body_str.to_string()
        };
        let Ok(payload) = serde_json::from_str::<Value>(&payload_str) else {
            return (400, json!({"error": "invalid payload"}));
        };
        let token = payload.get("verification_token").and_then(Value::as_str).unwrap_or("");
        if !ct_eq(token.as_bytes(), self.config.kofi_token.as_bytes()) {
            return (401, json!({"error": "unauthorized"}));
        }
        let tx_id = payload.get("kofi_transaction_id").and_then(Value::as_str).unwrap_or("").trim();
        if tx_id.is_empty() {
            return (400, json!({"error": "missing kofi_transaction_id"}));
        }
        let amount_str = payload.get("amount").and_then(Value::as_str).unwrap_or("0");
        let amount_cents = (amount_str.parse::<f64>().unwrap_or(0.0) * 100.0).round() as i64;
        let currency = payload.get("currency").and_then(Value::as_str).unwrap_or("USD");
        let from_name = payload.get("from_name").and_then(Value::as_str).unwrap_or("");
        let message = payload.get("message").and_then(Value::as_str).unwrap_or("");
        let kind = payload.get("type").and_then(Value::as_str).unwrap_or("Donation");
        let is_public = payload.get("is_public").and_then(Value::as_bool).unwrap_or(false);
        let account = self.match_support_code_in_message(message).await;

        let _ = sqlx::query(
            "INSERT OR IGNORE INTO payments (provider, provider_id, kind, amount_cents, currency, from_name, \
             message, is_public, account, linked_by, received_at) VALUES ('kofi', ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(tx_id)
        .bind(kind)
        .bind(amount_cents)
        .bind(currency)
        .bind(from_name)
        .bind(message)
        .bind(i64::from(is_public))
        .bind(&account)
        .bind(account.as_ref().map(|_| "code"))
        .bind(now_ms())
        .execute(&self.support)
        .await;
        if let Some(acc) = &account {
            self.grant_supporter_perks(acc).await;
        }
        (200, json!({"ok": true}))
    }

    /// Handles `POST /hooks/github-sponsors` with `X-Hub-Signature-256` HMAC-SHA256 verification.
    pub async fn handle_github_sponsors_webhook(
        &self,
        event_type: &str,
        signature: Option<&str>,
        body: &[u8],
    ) -> (u16, Value) {
        if self.config.github_sponsors_secret.is_empty() {
            return (404, json!({"error": "this provider is not set up here"}));
        }
        let expected = format!("sha256={}", hmac_sha256_hex(self.config.github_sponsors_secret.as_bytes(), body));
        let Some(sig) = signature else {
            return (401, json!({"error": "missing signature"}));
        };
        if !ct_eq(sig.as_bytes(), expected.as_bytes()) {
            return (401, json!({"error": "bad signature"}));
        }
        if event_type == "ping" {
            return (200, json!({"ok": true, "event": "ping"}));
        }
        let Ok(payload) = serde_json::from_slice::<Value>(body) else {
            return (400, json!({"error": "invalid json"}));
        };
        let action = payload.get("action").and_then(Value::as_str).unwrap_or("");
        let sp = &payload["sponsorship"];
        let gh_id = sp["sponsor"]["id"].as_i64().unwrap_or(0);
        let login = sp["sponsor"]["login"].as_str().unwrap_or("");
        let cents = sp["tier"]["monthly_price_in_cents"].as_i64().unwrap_or(0);
        let active = !matches!(action, "cancelled");
        if gh_id > 0 {
            let account: Option<String> =
                sqlx::query_scalar("SELECT `account` FROM `github_link` WHERE `githubId` = ?")
                    .bind(gh_id)
                    .fetch_optional(&self.admin)
                    .await
                    .ok()
                    .flatten();
            let now = now_ms();
            let _ = sqlx::query(
                "INSERT OR REPLACE INTO sponsorships (github_id, login, monthly_cents, active, account, started_at, updated_at) \
                 VALUES (?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(gh_id)
            .bind(login)
            .bind(cents)
            .bind(i64::from(active))
            .bind(&account)
            .bind(now)
            .bind(now)
            .execute(&self.support)
            .await;
            if active && cents > 0 {
                let pid = format!("gh-{gh_id}-{}", now / (24 * 60 * 60 * 1000));
                let _ = sqlx::query(
                    "INSERT OR IGNORE INTO payments (provider, provider_id, kind, amount_cents, currency, from_name, \
                     is_public, account, linked_by, received_at, sponsor_id) \
                     VALUES ('github', ?, 'sponsorship', ?, 'USD', ?, 1, ?, ?, ?, ?)",
                )
                .bind(&pid)
                .bind(cents)
                .bind(login)
                .bind(&account)
                .bind(account.as_ref().map(|_| "github"))
                .bind(now)
                .bind(gh_id)
                .execute(&self.support)
                .await;
                if let Some(acc) = &account {
                    self.grant_supporter_perks(acc).await;
                }
            }
        }
        (200, json!({"ok": true}))
    }

    async fn match_support_code_in_message(&self, message: &str) -> Option<String> {
        for word in message.split_whitespace() {
            let trimmed = word.trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '-');
            if trimmed.to_ascii_uppercase().starts_with("PM-") {
                if let Ok(Some(acc)) =
                    sqlx::query_scalar::<_, String>("SELECT account FROM codes WHERE UPPER(code) = ?")
                        .bind(trimmed.to_ascii_uppercase())
                        .fetch_optional(&self.support)
                        .await
                {
                    return Some(acc);
                }
            }
        }
        None
    }

    async fn grant_supporter_perks(&self, account: &str) {
        let now = now_ms();
        const THANK_YOU: [(&str, &str); 6] = [
            ("sleeve", "supporter"),
            ("playmat", "patron"),
            ("frame", "supporter-ring"),
            ("title", "patron"),
            ("flair", "heart"),
            ("pet", "party-corgi"),
        ];
        for (kind, item) in THANK_YOU {
            let _ = sqlx::query(
                "INSERT OR IGNORE INTO perks (account, kind, item, source, granted_at) VALUES (?, ?, ?, 'support', ?)",
            )
            .bind(account)
            .bind(kind)
            .bind(item)
            .bind(now)
            .execute(&self.support)
            .await;
        }
    }

    // -------------------------------------------------------------------------
    // Internal helpers
    // -------------------------------------------------------------------------

    fn session_user(&self, caller: &Caller) -> Option<String> {
        if let Some(u) = &caller.user {
            return Some(u.clone());
        }
        let live = self.live.lock().unwrap();
        let sid = live.by_connection.get(&caller.connection)?;
        live.sessions.get(sid).map(|s| s.info.user_name.clone())
    }

    async fn require_account(&self, caller: &Caller) -> Result<(String, String), Outcome> {
        let Some(user) = self.session_user(caller) else {
            return Err(Outcome::error(NOT_AUTHORIZED, "Sign in first"));
        };
        if !self.config.accounts {
            return Err(Outcome::error(INVALID_PARAMS, "This server has no accounts"));
        }
        let row = sqlx::query("SELECT name, email FROM authorized_user WHERE name = ?")
            .bind(&user)
            .fetch_optional(&self.accounts)
            .await
            .ok()
            .flatten();
        match row {
            Some(r) => Ok((r.try_get(0).unwrap_or(user), r.try_get(1).unwrap_or_default())),
            None => Err(Outcome::error(INVALID_PARAMS, format!("There is no account named {user}"))),
        }
    }

    async fn ensure_sso_account(&self, name: &str) -> String {
        if let Ok(Some(existing)) = sqlx::query_scalar::<_, String>("SELECT name FROM authorized_user WHERE name = ?")
            .bind(name)
            .fetch_optional(&self.accounts)
            .await
        {
            return existing;
        }
        let salt = random_bytes(16);
        let pw = random_hex(16);
        let digest = shiro_hash(&pw, &salt, SHIRO_ITERATIONS);
        let _ = sqlx::query(
            "INSERT OR IGNORE INTO authorized_user (name, password, salt, hashAlgorithm, hashIterations, email, active) \
             VALUES (?, ?, ?, 'SHA-256', ?, ?, 1)",
        )
        .bind(name)
        .bind(base64_encode(&digest))
        .bind(base64_encode(&salt))
        .bind(SHIRO_ITERATIONS)
        .bind(format!("{name}@sso.local"))
        .execute(&self.accounts)
        .await;
        name.to_string()
    }

    async fn verify_password(&self, name: &str, password: &str, now: i64) -> Result<String, String> {
        let row = sqlx::query(
            "SELECT name, password, salt, hashAlgorithm, hashIterations, active, lockedUntil \
             FROM authorized_user WHERE name = ?",
        )
        .bind(name)
        .fetch_optional(&self.accounts)
        .await
        .ok()
        .flatten();
        let Some(row) = row else {
            return Err(String::new());
        };
        let canonical: String = row.try_get(0).unwrap_or_default();
        let stored_pw: String = row.try_get(1).unwrap_or_default();
        let salt_b64: String = row.try_get(2).unwrap_or_default();
        let algo: String = row.try_get(3).unwrap_or_else(|_| "SHA-256".into());
        let iters: i32 = row.try_get(4).unwrap_or(SHIRO_ITERATIONS);
        let active: bool = row.try_get(5).unwrap_or(true);
        let locked_str: Option<String> = row.try_get(6).ok().flatten();
        if !active {
            return Err("Account is deactivated".into());
        }
        if locked_str.as_deref().and_then(parse_date).is_some_and(|t| t > now) {
            return Err("Account is temporarily locked".into());
        }
        if shiro_verify(password, &stored_pw, &salt_b64, &algo, iters) {
            Ok(canonical)
        } else {
            Err(String::new())
        }
    }

    async fn verify_remember_token(&self, name: &str, token: &str, now: i64) -> Option<String> {
        let hash = sha256_hex(token.as_bytes());
        let row = sqlx::query("SELECT name, lastUsed FROM remembered_login WHERE tokenHash = ?")
            .bind(&hash)
            .fetch_optional(&self.accounts)
            .await
            .ok()
            .flatten()?;
        let stored_name: String = row.try_get(0).ok()?;
        let last_used: i64 = row.try_get(1).unwrap_or(0);
        if !stored_name.eq_ignore_ascii_case(name) || now - last_used > REMEMBERED_TTL_MS {
            let _ = sqlx::query("DELETE FROM remembered_login WHERE tokenHash = ?")
                .bind(&hash)
                .execute(&self.accounts)
                .await;
            return None;
        }
        let _ = sqlx::query("UPDATE remembered_login SET lastUsed = ? WHERE tokenHash = ?")
            .bind(now)
            .bind(&hash)
            .execute(&self.accounts)
            .await;
        Some(stored_name)
    }

    fn check_throttle(&self, ip_key: &str, name_key: &str, now: i64) -> Option<i64> {
        let live = self.live.lock().unwrap();
        let a = live.throttle.get(ip_key).map(|t| t.locked_until - now).unwrap_or(0);
        let b = live.throttle.get(name_key).map(|t| t.locked_until - now).unwrap_or(0);
        let wait = a.max(b);
        if wait > 0 {
            Some(wait)
        } else {
            None
        }
    }

    fn record_login_success(&self, ip_key: &str, name_key: &str) {
        let mut live = self.live.lock().unwrap();
        live.throttle.remove(ip_key);
        live.throttle.remove(name_key);
    }

    fn record_login_failure(&self, ip_key: &str, name_key: &str, now: i64) {
        let mut live = self.live.lock().unwrap();
        for key in [ip_key, name_key] {
            let entry = live.throttle.entry(key.to_string()).or_insert(ThrottleEntry { failures: 0, locked_until: 0 });
            entry.failures += 1;
            if entry.failures >= 3 {
                let secs = (1i64 << (entry.failures - 3).min(9)).min(300);
                entry.locked_until = now + secs * 1000;
            }
        }
    }

    fn take_rate_slot(&self, key: &str, now: i64, max_per_hour: usize) -> bool {
        let mut live = self.live.lock().unwrap();
        let slots = live.rate_slots.entry(key.to_string()).or_default();
        let cutoff = now - 3_600_000;
        slots.retain(|&t| t > cutoff);
        if slots.len() >= max_per_hour {
            return false;
        }
        slots.push(now);
        true
    }

    async fn setting_value(&self, name: &str) -> Option<String> {
        sqlx::query_scalar("SELECT `value` FROM `admin_setting` WHERE `name` = ?")
            .bind(name)
            .fetch_optional(&self.admin)
            .await
            .ok()
            .flatten()
    }

    async fn set_setting_raw(&self, name: &str, value: &str, actor: &str) {
        let _ = sqlx::query(
            "INSERT OR REPLACE INTO `admin_setting` (`name`, `value`, `changedBy`, `changedAt`) VALUES (?, ?, ?, ?)",
        )
        .bind(name)
        .bind(value)
        .bind(actor)
        .bind(now_ms())
        .execute(&self.admin)
        .await;
    }

    async fn current_access_mode(&self) -> String {
        if let Some(m) = self.live.lock().unwrap().access_mode.clone() {
            return m;
        }
        let m = self.setting_value("access.mode").await.unwrap_or_else(|| "open".into());
        self.live.lock().unwrap().access_mode = Some(m.clone());
        m
    }

    async fn current_notice(&self) -> String {
        if let Some(n) = self.live.lock().unwrap().notice.clone() {
            return n;
        }
        let n = self.setting_value("access.notice").await.unwrap_or_default();
        self.live.lock().unwrap().notice = Some(n.clone());
        n
    }

    async fn is_listed_name_or_email(&self, name: &str, email: &str) -> bool {
        let count: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM `allow_entry` WHERE LOWER(`name`) = ? OR LOWER(`email`) = ?")
                .bind(name.to_lowercase())
                .bind(email.to_lowercase())
                .fetch_one(&self.admin)
                .await
                .unwrap_or(0);
        count > 0
    }

    async fn is_allowlisted(&self, name: &str) -> bool {
        if !self.config.owner.is_empty() && name.eq_ignore_ascii_case(&self.config.owner) {
            return true;
        }
        let email: String = sqlx::query_scalar("SELECT email FROM authorized_user WHERE name = ?")
            .bind(name)
            .fetch_optional(&self.accounts)
            .await
            .ok()
            .flatten()
            .unwrap_or_default();
        self.is_listed_name_or_email(name, &email).await
    }

    async fn consume_invite(&self, code: &str, user: &str, now: i64) -> Result<(), String> {
        let row =
            sqlx::query("SELECT `expiresAt`, `maxUses`, `uses`, `revoked`, `usedBy` FROM `invite` WHERE `code` = ?")
                .bind(code)
                .fetch_optional(&self.admin)
                .await
                .ok()
                .flatten();
        let Some(row) = row else {
            return Err("Invite code not found".into());
        };
        let expires_at: i64 = row.try_get(0).unwrap_or(0);
        let max_uses: i64 = row.try_get(1).unwrap_or(0);
        let uses: i64 = row.try_get(2).unwrap_or(0);
        let revoked: bool = row.try_get(3).unwrap_or(false);
        let used_by: String = row.try_get(4).unwrap_or_default();
        if revoked {
            return Err("Invite code was revoked".into());
        }
        if expires_at > 0 && expires_at < now {
            return Err("Invite code expired".into());
        }
        if uses >= max_uses {
            return Err("Invite code has no uses left".into());
        }
        let next_used = if used_by.is_empty() { user.to_string() } else { format!("{used_by}, {user}") };
        let _ = sqlx::query("UPDATE `invite` SET `uses` = ?, `usedBy` = ? WHERE `code` = ?")
            .bind(uses + 1)
            .bind(&next_used)
            .bind(code)
            .execute(&self.admin)
            .await;
        Ok(())
    }

    async fn mode_outsiders(&self, mode: &str) -> Vec<String> {
        if mode != "allowlist" || !self.config.accounts {
            return Vec::new();
        }
        let mut out = Vec::new();
        for sess in self.online_sessions() {
            if sess.admin {
                continue;
            }
            if !self.is_allowlisted(&sess.user_name).await {
                out.push(sess.user_name);
            }
        }
        out
    }

    async fn entry_outsiders(&self, entry_id: i64) -> Vec<String> {
        if self.current_access_mode().await != "allowlist" || !self.config.accounts {
            return Vec::new();
        }
        let row = sqlx::query("SELECT `name`, `email` FROM `allow_entry` WHERE `id` = ?")
            .bind(entry_id)
            .fetch_optional(&self.admin)
            .await
            .ok()
            .flatten();
        let Some(row) = row else {
            return Vec::new();
        };
        let ename: Option<String> = row.try_get(0).ok().flatten();
        let eemail: Option<String> = row.try_get(1).ok().flatten();
        let mut out = Vec::new();
        for sess in self.online_sessions() {
            if sess.admin || (!self.config.owner.is_empty() && sess.user_name.eq_ignore_ascii_case(&self.config.owner))
            {
                continue;
            }
            let matches_name = ename.as_deref().is_some_and(|n| n.eq_ignore_ascii_case(&sess.user_name));
            let email: String = sqlx::query_scalar("SELECT email FROM authorized_user WHERE name = ?")
                .bind(&sess.user_name)
                .fetch_optional(&self.accounts)
                .await
                .ok()
                .flatten()
                .unwrap_or_default();
            let matches_email = eemail.as_deref().is_some_and(|e| e.eq_ignore_ascii_case(&email));
            if matches_name || matches_email {
                out.push(sess.user_name);
            }
        }
        out
    }

    async fn list_allow_entries(&self) -> Vec<Value> {
        sqlx::query("SELECT `id`, `name`, `email`, `note`, `addedBy`, `addedAt` FROM `allow_entry` ORDER BY `id` DESC")
            .fetch_all(&self.admin)
            .await
            .unwrap_or_default()
            .iter()
            .map(|r| {
                json!({
                    "id": r.try_get::<i64, _>(0).unwrap_or(0),
                    "name": r.try_get::<Option<String>, _>(1).ok().flatten(),
                    "email": r.try_get::<Option<String>, _>(2).ok().flatten(),
                    "note": r.try_get::<String, _>(3).unwrap_or_default(),
                    "addedBy": r.try_get::<String, _>(4).unwrap_or_default(),
                    "addedAt": r.try_get::<i64, _>(5).unwrap_or(0),
                })
            })
            .collect()
    }

    async fn list_invites(&self) -> Vec<Value> {
        sqlx::query(
            "SELECT `code`, `note`, `createdBy`, `createdAt`, `expiresAt`, `maxUses`, `uses`, `revoked`, `usedBy` \
             FROM `invite` ORDER BY `createdAt` DESC LIMIT 100",
        )
        .fetch_all(&self.admin)
        .await
        .unwrap_or_default()
        .iter()
        .map(|r| {
            json!({
                "code": r.try_get::<String, _>(0).unwrap_or_default(),
                "note": r.try_get::<String, _>(1).unwrap_or_default(),
                "createdBy": r.try_get::<String, _>(2).unwrap_or_default(),
                "createdAt": r.try_get::<i64, _>(3).unwrap_or(0),
                "expiresAt": r.try_get::<i64, _>(4).unwrap_or(0),
                "maxUses": r.try_get::<i64, _>(5).unwrap_or(1),
                "uses": r.try_get::<i64, _>(6).unwrap_or(0),
                "revoked": r.try_get::<bool, _>(7).unwrap_or(false),
                "usedBy": r.try_get::<String, _>(8).unwrap_or_default(),
            })
        })
        .collect()
    }

    async fn list_access_requests(&self) -> Vec<Value> {
        sqlx::query(
            "SELECT `id`, `name`, `email`, `note`, `createdAt`, `status`, `decidedBy`, `decidedAt` \
             FROM `access_request` ORDER BY CASE WHEN `status` = 'open' THEN 0 ELSE 1 END, `id` DESC LIMIT 50",
        )
        .fetch_all(&self.admin)
        .await
        .unwrap_or_default()
        .iter()
        .map(|r| {
            json!({
                "id": r.try_get::<i64, _>(0).unwrap_or(0),
                "name": r.try_get::<String, _>(1).unwrap_or_default(),
                "email": r.try_get::<String, _>(2).unwrap_or_default(),
                "note": r.try_get::<String, _>(3).unwrap_or_default(),
                "createdAt": r.try_get::<i64, _>(4).unwrap_or(0),
                "status": r.try_get::<String, _>(5).unwrap_or_default(),
                "decidedBy": r.try_get::<Option<String>, _>(6).ok().flatten(),
                "decidedAt": r.try_get::<i64, _>(7).unwrap_or(0),
            })
        })
        .collect()
    }

    async fn is_email_verified(&self, name: &str, email: &str) -> bool {
        sqlx::query_scalar::<_, i64>("SELECT 1 FROM email_verified WHERE name = ? AND email = ?")
            .bind(name)
            .bind(email)
            .fetch_optional(&self.accounts)
            .await
            .ok()
            .flatten()
            .is_some()
    }

    async fn account_row_json(&self, row: &sqlx::sqlite::SqliteRow, is_admin: bool) -> Value {
        let name: String = row.try_get(0).unwrap_or_default();
        let email: String = row.try_get(1).unwrap_or_default();
        let active: bool = row.try_get(2).unwrap_or(true);
        let locked: Option<String> = row.try_get(3).ok().flatten();
        let muted: Option<String> = row.try_get(4).ok().flatten();
        let last_conn: Option<String> = row.try_get(5).ok().flatten();
        let now = now_ms();
        let locked_until = locked.as_deref().and_then(parse_date).filter(|&t| t > now).unwrap_or(0);
        let muted_until = muted.as_deref().and_then(parse_date).filter(|&t| t > now).unwrap_or(0);
        let last_connection = last_conn.as_deref().and_then(parse_date).unwrap_or(0);
        let verified = self.is_email_verified(&name, &email).await;
        let allowlisted = self.is_listed_name_or_email(&name, &email).await;
        let staff_role: Option<String> =
            if !self.config.owner.is_empty() && name.eq_ignore_ascii_case(&self.config.owner) {
                Some("owner".into())
            } else {
                sqlx::query_scalar("SELECT `role` FROM `admin_staff` WHERE `key` = ?")
                    .bind(name.to_lowercase())
                    .fetch_optional(&self.admin)
                    .await
                    .ok()
                    .flatten()
            };
        let career = if let Some(c) = self.career_pool() {
            let key = name.to_lowercase();
            match sqlx::query_scalar::<_, i64>("SELECT 1 FROM profile WHERE user = ?")
                .bind(&key)
                .fetch_optional(&c)
                .await
            {
                Ok(found) => found.is_some(),
                Err(_) => sqlx::query_scalar::<_, i64>("SELECT 1 FROM career_profile WHERE LOWER(player) = ?")
                    .bind(&key)
                    .fetch_optional(&c)
                    .await
                    .ok()
                    .flatten()
                    .is_some(),
            }
        } else {
            false
        };
        json!({
            "name": name,
            "email": if is_admin { Value::String(email) } else { Value::Null },
            "emailVerified": verified,
            "active": active,
            "lockedUntil": locked_until,
            "mutedUntil": muted_until,
            "lastConnection": last_connection,
            "online": self.is_online(&name),
            "allowlisted": allowlisted,
            "staffRole": staff_role,
            "career": career,
        })
    }

    async fn reports_involving(&self, name: &str, limit: i64) -> Vec<Value> {
        sqlx::query(
            "SELECT `id`, `reporter`, `reported`, `reason`, `details`, `gameId`, `createdAt`, `open`, `resolution`, `closedAt` \
             FROM `player_report` WHERE LOWER(`reporter`) = ? OR LOWER(`reported`) = ? ORDER BY `id` DESC LIMIT ?",
        )
        .bind(name.to_lowercase())
        .bind(name.to_lowercase())
        .bind(limit)
        .fetch_all(&self.reports)
        .await
        .unwrap_or_default()
        .iter()
        .map(|r| {
            json!({
                "id": r.try_get::<i64, _>(0).unwrap_or(0),
                "reporter": r.try_get::<String, _>(1).unwrap_or_default(),
                "reported": r.try_get::<String, _>(2).unwrap_or_default(),
                "reason": r.try_get::<String, _>(3).unwrap_or_default(),
                "details": r.try_get::<String, _>(4).unwrap_or_default(),
                "gameId": r.try_get::<Option<String>, _>(5).ok().flatten(),
                "createdAt": r.try_get::<i64, _>(6).unwrap_or(0),
                "open": r.try_get::<bool, _>(7).unwrap_or(true),
                "resolution": r.try_get::<Option<String>, _>(8).ok().flatten(),
                "closedAt": r.try_get::<i64, _>(9).unwrap_or(0),
            })
        })
        .collect()
    }

    async fn feedback_from(&self, name: &str, limit: i64) -> Vec<Value> {
        sqlx::query(
            "SELECT `id`, `createdAt`, `userName`, `type`, `title`, `message`, `context`, `status`, `note`, `handledBy`, `handledAt` \
             FROM `admin_feedback` WHERE LOWER(`userName`) = ? ORDER BY `id` DESC LIMIT ?",
        )
        .bind(name.to_lowercase())
        .bind(limit)
        .fetch_all(&self.admin)
        .await
        .unwrap_or_default()
        .iter()
        .map(feedback_row_json)
        .collect()
    }

    async fn audit_for(&self, name: &str, limit: i64) -> Vec<Value> {
        sqlx::query(
            "SELECT `id`, `at`, `actor`, `action`, `target`, `detail`, `reason` \
             FROM `audit_entry` WHERE LOWER(`target`) = ? ORDER BY `id` DESC LIMIT ?",
        )
        .bind(name.to_lowercase())
        .bind(limit)
        .fetch_all(&self.admin)
        .await
        .unwrap_or_default()
        .iter()
        .map(|r| {
            json!({
                "id": r.try_get::<i64, _>(0).unwrap_or(0),
                "at": r.try_get::<i64, _>(1).unwrap_or(0),
                "actor": r.try_get::<String, _>(2).unwrap_or_default(),
                "action": r.try_get::<String, _>(3).unwrap_or_default(),
                "target": r.try_get::<Option<String>, _>(4).ok().flatten(),
                "detail": r.try_get::<Option<String>, _>(5).ok().flatten(),
                "reason": r.try_get::<Option<String>, _>(6).ok().flatten(),
            })
        })
        .collect()
    }

    async fn export_account_json(&self, name: &str) -> String {
        let acc = sqlx::query(
            "SELECT name, email, active, lockedUntil, chatLockedUntil, lastConnection FROM authorized_user WHERE name = ?",
        )
        .bind(name)
        .fetch_optional(&self.accounts)
        .await
        .ok()
        .flatten();
        let email = acc.as_ref().and_then(|r| r.try_get::<String, _>(1).ok()).unwrap_or_default();
        let verified = self.is_email_verified(name, &email).await;
        let decks: Vec<Value> =
            sqlx::query("SELECT `deckId`, `name`, `updatedAt`, `deleted`, `data` FROM `web_deck` WHERE `owner` = ?")
                .bind(name.to_lowercase())
                .fetch_all(&self.decks)
                .await
                .unwrap_or_default()
                .iter()
                .map(|r| {
                    json!({
                        "deckId": r.try_get::<String, _>(0).unwrap_or_default(),
                        "name": r.try_get::<String, _>(1).unwrap_or_default(),
                        "updatedAt": r.try_get::<i64, _>(2).unwrap_or(0),
                        "deleted": r.try_get::<bool, _>(3).unwrap_or(false),
                        "data": r.try_get::<Option<String>, _>(4).ok().flatten(),
                    })
                })
                .collect();
        let reports = self.reports_involving(name, 500).await;
        let feedback = self.feedback_from(name, 500).await;
        let out = json!({
            "exportedAt": now_ms(),
            "account": {
                "name": name,
                "email": email,
                "active": acc.as_ref().and_then(|r| r.try_get::<bool, _>(2).ok()).unwrap_or(true),
                "emailVerified": verified,
            },
            "decks": decks,
            "reports": reports,
            "feedback": feedback,
        });
        serde_json::to_string_pretty(&out).unwrap_or_else(|_| "{}".into())
    }

    async fn delete_account_data(&self, name: &str, reason: &str) {
        let lc = name.to_lowercase();
        let _ = sqlx::query("DELETE FROM authorized_user WHERE name = ?").bind(name).execute(&self.accounts).await;
        let _ = sqlx::query("DELETE FROM remembered_login WHERE name = ?").bind(name).execute(&self.accounts).await;
        let _ = sqlx::query("DELETE FROM email_verified WHERE name = ?").bind(name).execute(&self.accounts).await;
        let _ = sqlx::query("DELETE FROM `web_deck` WHERE `owner` = ?").bind(&lc).execute(&self.decks).await;
        let _ = sqlx::query("DELETE FROM `web_deck_share` WHERE `owner` = ?").bind(&lc).execute(&self.decks).await;
        let _ = sqlx::query("DELETE FROM `admin_staff` WHERE `key` = ?").bind(&lc).execute(&self.admin).await;
        let _ = sqlx::query("DELETE FROM `allow_entry` WHERE LOWER(`name`) = ?").bind(&lc).execute(&self.admin).await;
        let _ =
            sqlx::query("DELETE FROM `github_link` WHERE LOWER(`account`) = ?").bind(&lc).execute(&self.admin).await;
        let _ = sqlx::query("DELETE FROM `oidc_link` WHERE LOWER(`account`) = ?").bind(&lc).execute(&self.admin).await;
        let _ = sqlx::query("DELETE FROM `admin_feedback` WHERE LOWER(`userName`) = ?")
            .bind(&lc)
            .execute(&self.admin)
            .await;
        let _ = sqlx::query("DELETE FROM `player_report` WHERE LOWER(`reporter`) = ? OR LOWER(`reported`) = ?")
            .bind(&lc)
            .bind(&lc)
            .execute(&self.reports)
            .await;
        let _ = sqlx::query("DELETE FROM codes WHERE account = ?").bind(name).execute(&self.support).await;
        let _ = sqlx::query("DELETE FROM perks WHERE account = ?").bind(name).execute(&self.support).await;
        let _ = sqlx::query("DELETE FROM looks WHERE account = ?").bind(name).execute(&self.support).await;
        let _ = sqlx::query("DELETE FROM prefs WHERE account = ?").bind(name).execute(&self.support).await;
        let _ = sqlx::query("DELETE FROM notices WHERE account = ?").bind(name).execute(&self.support).await;
        // Payments stay in ledger, anonymized
        let _ =
            sqlx::query("UPDATE payments SET account = NULL WHERE account = ?").bind(name).execute(&self.support).await;
        self.evict_user(name, 4000, reason);
    }

    async fn build_settings_json(&self) -> Value {
        let defs: [(&str, &str, Option<&str>); 19] = [
            ("registration", "open", (!self.config.accounts).then_some("This server has no accounts")),
            (
                "career",
                if self.config.career_env_off { "off" } else { "on" },
                self.config.career_env_off.then_some("Off in the server's environment (XMAGE_CAREER=off)"),
            ),
            ("sharedDecks", "on", (!self.config.accounts).then_some("This server has no accounts")),
            ("maxAiOpponents", "", None),
            ("maxSecondsIdle", "600", None),
            ("batchConcurrency", "2", None),
            ("batchGamesPerDay", "20", None),
            ("progressXpPercent", "100", None),
            ("progressCoinPercent", "100", None),
            ("directory", "on", (!self.config.accounts).then_some("This server has no accounts")),
            ("discord.tables", "on", None),
            ("discord.events", "on", None),
            ("discord.matches", "on", None),
            ("discord.staff", "on", None),
            ("discord.joins", "off", None),
            ("support.enabled", "on", None),
            ("support.goalCents", "4000", None),
            ("support.kofiUrl", "", None),
            ("support.sponsorsUrl", "", None),
        ];
        let stored_rows = sqlx::query("SELECT `name`, `value`, `changedBy`, `changedAt` FROM `admin_setting`")
            .fetch_all(&self.admin)
            .await
            .unwrap_or_default();
        let mut stored: HashMap<String, (String, String, i64)> = HashMap::new();
        for r in stored_rows {
            let k: String = r.try_get(0).unwrap_or_default();
            let v: String = r.try_get(1).unwrap_or_default();
            let by: String = r.try_get(2).unwrap_or_default();
            let at: i64 = r.try_get(3).unwrap_or(0);
            stored.insert(k, (v, by, at));
        }
        let mut settings = Vec::with_capacity(defs.len() + 2);
        for (name, cfg, locked) in defs {
            let entry = stored.get(name);
            settings.push(json!({
                "name": name,
                "value": entry.map(|e| e.0.as_str()).unwrap_or(cfg),
                "configValue": cfg,
                "changed": entry.is_some(),
                "changedBy": entry.map(|e| e.1.as_str()),
                "changedAt": entry.map(|e| e.2).unwrap_or(0),
                "locked": locked,
            }));
        }
        for (name, cfg) in [("support.costs", DEFAULT_SUPPORT_COSTS), ("support.discordAmounts", "off")] {
            let entry = stored.get(name);
            settings.push(json!({
                "name": name,
                "value": entry.map(|e| e.0.as_str()).unwrap_or(cfg),
                "configValue": cfg,
                "changed": entry.is_some(),
                "changedBy": entry.map(|e| e.1.as_str()),
                "changedAt": entry.map(|e| e.2).unwrap_or(0),
                "locked": Value::Null,
            }));
        }
        json!({
            "settings": settings,
            "discordLobby": self.config.discord_lobby_webhook.is_some(),
            "discordStaff": self.config.discord_staff_webhook.is_some(),
            "maintenance": self.maintenance_plan().map(|m| m.to_json()),
        })
    }
}

// =============================================================================
// Crypto & Utility Helpers (zero extra crate dependencies)
// =============================================================================

/// Apache Shiro `SimpleHash("SHA-256", password, salt_bytes, iterations)`.
pub fn shiro_hash(password: &str, salt: &[u8], iterations: i32) -> [u8; 32] {
    let iters = iterations.max(1);
    let mut hasher = Sha256::new();
    if !salt.is_empty() {
        hasher.update(salt);
    }
    hasher.update(password.as_bytes());
    let mut digest: [u8; 32] = hasher.finalize().into();
    for _ in 1..iters {
        let mut h = Sha256::new();
        h.update(digest);
        digest = h.finalize().into();
    }
    digest
}

/// Verifies a password against an Apache Shiro hashed entry from `authorized_user.db`.
pub fn shiro_verify(password: &str, stored_b64: &str, salt_b64: &str, algo: &str, iterations: i32) -> bool {
    if !algo.eq_ignore_ascii_case("SHA-256") && !algo.eq_ignore_ascii_case("SHA256") {
        return false;
    }
    let (Some(expected), Some(salt)) = (base64_decode(stored_b64), base64_decode(salt_b64)) else {
        return false;
    };
    let actual = shiro_hash(password, &salt, iterations);
    ct_eq(&actual, &expected)
}

pub fn sha256_hex(input: &[u8]) -> String {
    let digest = Sha256::digest(input);
    hex_encode(&digest)
}

pub fn hmac_sha256_hex(key: &[u8], msg: &[u8]) -> String {
    const BLOCK: usize = 64;
    let mut k_block = [0u8; BLOCK];
    if key.len() > BLOCK {
        let hashed = Sha256::digest(key);
        k_block[..32].copy_from_slice(&hashed);
    } else {
        k_block[..key.len()].copy_from_slice(key);
    }
    let mut ipad = [0x36u8; BLOCK];
    let mut opad = [0x5cu8; BLOCK];
    for i in 0..BLOCK {
        ipad[i] ^= k_block[i];
        opad[i] ^= k_block[i];
    }
    let mut inner = Sha256::new();
    inner.update(ipad);
    inner.update(msg);
    let inner_hash = inner.finalize();

    let mut outer = Sha256::new();
    outer.update(opad);
    outer.update(inner_hash);
    hex_encode(&outer.finalize())
}

pub fn ct_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

pub fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

pub fn base64_encode(input: &[u8]) -> String {
    const TBL: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TBL[((n >> 18) & 63) as usize] as char);
        out.push(TBL[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 { TBL[((n >> 6) & 63) as usize] as char } else { '=' });
        out.push(if chunk.len() > 2 { TBL[(n & 63) as usize] as char } else { '=' });
    }
    out
}

pub fn base64_decode(input: &str) -> Option<Vec<u8>> {
    let clean: Vec<u8> = input.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    if !clean.len().is_multiple_of(4) {
        return None;
    }
    let mut out = Vec::with_capacity(clean.len() / 4 * 3);
    for chunk in clean.as_chunks::<4>().0 {
        let mut v = [0u32; 4];
        let mut pad = 0;
        for (i, &c) in chunk.iter().enumerate() {
            if c == b'=' {
                pad += 1;
                v[i] = 0;
            } else {
                v[i] = match c {
                    b'A'..=b'Z' => (c - b'A') as u32,
                    b'a'..=b'z' => (c - b'a' + 26) as u32,
                    b'0'..=b'9' => (c - b'0' + 52) as u32,
                    b'+' => 62,
                    b'/' => 63,
                    _ => return None,
                };
            }
        }
        let n = (v[0] << 18) | (v[1] << 12) | (v[2] << 6) | v[3];
        out.push(((n >> 16) & 0xff) as u8);
        if pad < 2 {
            out.push(((n >> 8) & 0xff) as u8);
        }
        if pad < 1 {
            out.push((n & 0xff) as u8);
        }
    }
    Some(out)
}

fn random_bytes(len: usize) -> Vec<u8> {
    let mut buf = vec![0u8; len];
    let _ = getrandom::getrandom(&mut buf);
    buf
}

fn random_hex(len: usize) -> String {
    hex_encode(&random_bytes(len))
}

fn random_six_digits() -> String {
    let b = random_bytes(4);
    let n = u32::from_be_bytes([b[0], b[1], b[2], b[3]]) % 1_000_000;
    format!("{n:06}")
}

pub fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

fn current_utc_month_start_ms() -> i64 {
    let secs = now_ms() / 1000;
    let days = secs.div_euclid(86400);
    // Approximate start of current 30-day calendar window (exact Gregorian day-1 calculation)
    let (y, m, _) = civil_from_days(days);
    days_from_civil(y, m, 1) * 86_400_000
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = (z - era * 146097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (y + if m <= 2 { 1 } else { 0 }, m as u32, d as u32)
}

fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = y - if m <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = (y - era * 400) as u64;
    let m = m as u64;
    let d = d as u64;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe as i64 - 719468
}

fn format_date(ms: i64) -> String {
    let secs = ms.div_euclid(1000);
    let days = secs.div_euclid(86400);
    let rem = secs.rem_euclid(86400);
    let (y, m, d) = civil_from_days(days);
    format!("{y:04}-{m:02}-{d:02} {:02}:{:02}:{:02}", rem / 3600, (rem % 3600) / 60, rem % 60)
}

fn parse_date(s: &str) -> Option<i64> {
    if let Ok(n) = s.parse::<i64>() {
        return Some(n);
    }
    let parts: Vec<&str> = s.split(['-', ' ', ':']).collect();
    if parts.len() < 6 {
        return None;
    }
    let y: i64 = parts[0].parse().ok()?;
    let m: u32 = parts[1].parse().ok()?;
    let d: u32 = parts[2].parse().ok()?;
    let hh: i64 = parts[3].parse().ok()?;
    let mm: i64 = parts[4].parse().ok()?;
    let ss: i64 = parts[5].parse().ok()?;
    Some((days_from_civil(y, m, d) * 86400 + hh * 3600 + mm * 60 + ss) * 1000)
}

fn mask_email(email: &str) -> String {
    let Some((local, domain)) = email.split_once('@') else {
        return String::new();
    };
    let first = local.chars().next().map(|c| c.to_string()).unwrap_or_default();
    format!("{first}***@{domain}")
}

fn feedback_row_json(r: &sqlx::sqlite::SqliteRow) -> Value {
    json!({
        "id": r.try_get::<i64, _>(0).unwrap_or(0),
        "createdAt": r.try_get::<i64, _>(1).unwrap_or(0),
        "userName": r.try_get::<String, _>(2).unwrap_or_default(),
        "type": r.try_get::<String, _>(3).unwrap_or_default(),
        "title": r.try_get::<String, _>(4).unwrap_or_default(),
        "message": r.try_get::<String, _>(5).unwrap_or_default(),
        "context": r.try_get::<String, _>(6).unwrap_or_default(),
        "status": r.try_get::<String, _>(7).unwrap_or_default(),
        "note": r.try_get::<Option<String>, _>(8).ok().flatten(),
        "handledBy": r.try_get::<Option<String>, _>(9).ok().flatten(),
        "handledAt": r.try_get::<i64, _>(10).unwrap_or(0),
    })
}

fn deck_metadata_from_json(data: &str) -> (String, Vec<String>, usize, usize) {
    let Ok(v) = serde_json::from_str::<Value>(data) else {
        return (String::new(), Vec::new(), 0, 0);
    };
    let format = v.get("format").and_then(Value::as_str).unwrap_or("").to_string();
    let colors = v
        .get("colors")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect())
        .unwrap_or_default();
    let main_count = v.get("cards").and_then(Value::as_array).map(|a| a.len()).unwrap_or(0);
    let side_count = v.get("sideboard").and_then(Value::as_array).map(|a| a.len()).unwrap_or(0);
    (format, colors, main_count, side_count)
}

fn p_str(params: &[Value], idx: usize) -> &str {
    params.get(idx).and_then(Value::as_str).unwrap_or("")
}

fn p_opt_str(params: &[Value], idx: usize) -> Option<String> {
    params.get(idx).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string)
}

fn url_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn url_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'+' {
            out.push(b' ');
            i += 1;
        } else if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(val) = u8::from_str_radix(hex, 16) {
                    out.push(val);
                    i += 3;
                    continue;
                }
            }
            out.push(bytes[i]);
            i += 1;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn req(method: &str, params: Vec<Value>) -> Request {
        Request { id: Some(json!(1)), method: method.into(), params }
    }

    #[test]
    fn shiro_password_roundtrip_and_hmac() {
        let salt = b"0123456789abcdef";
        let digest = shiro_hash("hunter2", salt, 1024);
        let pw_b64 = base64_encode(&digest);
        let salt_b64 = base64_encode(salt);
        assert!(shiro_verify("hunter2", &pw_b64, &salt_b64, "SHA-256", 1024));
        assert!(!shiro_verify("wrong", &pw_b64, &salt_b64, "SHA-256", 1024));
        // RFC 4231 Test Case 2: key = "Jefe", data = "what do ya want for nothing?"
        assert_eq!(
            hmac_sha256_hex(b"Jefe", b"what do ya want for nothing?"),
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
        );
    }

    #[tokio::test]
    async fn register_login_remember_restore_and_eviction() {
        let cfg = ServerConfig {
            accounts: true,
            admin_password: "secret".into(),
            owner: "Alice".into(),
            ..ServerConfig::default()
        };
        let mgr = SessionManager::in_memory(cfg).await.unwrap();
        let (tx1, mut rx1) = mpsc::unbounded_channel();
        let (tx2, _rx2) = mpsc::unbounded_channel();
        mgr.register_connection(1, "127.0.0.1", tx1);
        mgr.register_connection(2, "127.0.0.2", tx2);

        let c1 = Caller { ip: "127.0.0.1".into(), connection: 1, ..Caller::default() };
        let res = mgr
            .call(
                &c1,
                &req(
                    "authRegister",
                    vec![json!("s1"), json!("Alice"), json!("password123"), json!("alice@example.com")],
                ),
            )
            .await;
        assert_eq!(res, Outcome::Result(json!(true)));

        // Login on conn 1
        let res = mgr.call(&c1, &req("connectUser", vec![json!("Alice"), json!("password123"), json!("s1")])).await;
        assert_eq!(res, Outcome::Result(json!(true)));

        let c1_authed =
            Caller { user: Some("Alice".into()), account: true, session_id: Some("s1".into()), ..c1.clone() };
        let Outcome::Result(Value::String(remember)) =
            mgr.call(&c1_authed, &req("authRememberLogin", vec![json!("s1")])).await
        else {
            panic!("expected remember token");
        };
        let Outcome::Result(Value::String(restore)) =
            mgr.call(&c1_authed, &req("sessionGetRestoreToken", vec![json!("s1")])).await
        else {
            panic!("expected restore token");
        };

        // Login on conn 2 with remember token evicts conn 1 with 4001
        let c2 = Caller { ip: "127.0.0.2".into(), connection: 2, ..Caller::default() };
        let res = mgr
            .call(
                &c2,
                &req(
                    "connectUser",
                    vec![json!("Alice"), json!(""), json!("s2"), json!(""), json!(""), json!(""), json!(remember)],
                ),
            )
            .await;
        assert_eq!(res, Outcome::Result(json!(true)));
        let evicted = rx1.try_recv().expect("conn 1 should receive 4001 eviction");
        match evicted {
            PushEvent::Close { code, .. } => assert_eq!(code, 4001),
            _ => panic!("expected Close 4001"),
        }

        // Restore session token works on conn 1 again
        let res =
            mgr.call(&c1, &req("connectUser", vec![json!("Alice"), json!(""), json!("s3"), json!(restore)])).await;
        assert_eq!(res, Outcome::Result(json!(true)));
    }

    #[tokio::test]
    async fn settings_maintenance_staff_and_webhooks() {
        let cfg = ServerConfig {
            accounts: true,
            admin_password: "secret".into(),
            owner: "Alice".into(),
            kofi_token: "kofi-secret".into(),
            github_sponsors_secret: "gh-secret".into(),
            ..ServerConfig::default()
        };
        let mgr = SessionManager::in_memory(cfg).await.unwrap();
        let owner = Caller {
            user: Some("Alice".into()),
            account: true,
            ip: "127.0.0.1".into(),
            connection: 1,
            ..Caller::default()
        };

        // Maintenance announce & cancel
        let Outcome::Result(v) =
            mgr.call(&owner, &req("adminMaintenance", vec![json!(5), json!("Upgrading"), json!(true)])).await
        else {
            panic!("expected settings");
        };
        assert!(v["maintenance"]["startsAt"].as_i64().unwrap() > 0);
        assert!(mgr.is_maintenance_active());
        let Outcome::Result(v2) = mgr.call(&owner, &req("adminMaintenanceCancel", vec![])).await else {
            panic!("expected settings");
        };
        assert!(v2["maintenance"].is_null());

        // Ko-fi webhook
        let kofi_body = br#"data={"verification_token":"kofi-secret","kofi_transaction_id":"tx-1","amount":"5.00","currency":"USD","from_name":"Bob","message":"thanks"}"#;
        let (status, _) = mgr.handle_kofi_webhook(kofi_body).await;
        assert_eq!(status, 200);
        let (bad_status, _) = mgr.handle_kofi_webhook(br#"{"verification_token":"nope"}"#).await;
        assert_eq!(bad_status, 401);

        // GitHub Sponsors webhook
        let gh_body = br#"{"action":"created","sponsorship":{"sponsor":{"id":42,"login":"bob"},"tier":{"monthly_price_in_cents":1000}}}"#;
        let sig = format!("sha256={}", hmac_sha256_hex(b"gh-secret", gh_body));
        let (st, _) = mgr.handle_github_sponsors_webhook("sponsorship", Some(&sig), gh_body).await;
        assert_eq!(st, 200);
        let pub_json = mgr.public_support_json().await;
        assert_eq!(pub_json["raisedCents"].as_i64(), Some(1500));
    }

    #[test]
    fn server_config_canonical_and_fallback_env_vars() {
        static ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
        struct EnvGuard(Vec<(&'static str, Option<String>)>);
        impl Drop for EnvGuard {
            fn drop(&mut self) {
                for (k, v) in self.0.drain(..) {
                    match v {
                        Some(val) => std::env::set_var(k, val),
                        None => std::env::remove_var(k),
                    }
                }
            }
        }

        let _lock = ENV_LOCK.lock().unwrap();
        let keys = [
            "XMAGE_MAIL_SMTP_HOST",
            "XMAGE_MAIL_HOST",
            "XMAGE_MAILGUN_API_KEY",
            "XMAGE_OIDC_DISCOVERY",
            "XMAGE_OIDC_ISSUER",
            "XMAGE_OIDC_LABEL",
            "XMAGE_OIDC_NAME",
            "XMAGE_AUTH_TRUSTED_HEADER",
            "XMAGE_TRUSTED_HEADER",
            "XMAGE_PASSWORD_SIGNIN",
            "XMAGE_PASSWORDS_OFF",
        ];
        let saved = keys.iter().map(|&k| (k, std::env::var(k).ok())).collect();
        let _guard = EnvGuard(saved);
        for k in keys {
            std::env::remove_var(k);
        }

        // Canonical env var names
        std::env::set_var("XMAGE_MAIL_SMTP_HOST", "smtp.example.com");
        std::env::set_var("XMAGE_OIDC_DISCOVERY", "https://idp.example/.well-known/openid-configuration");
        std::env::set_var("XMAGE_OIDC_LABEL", "Pocket ID");
        std::env::set_var("XMAGE_AUTH_TRUSTED_HEADER", "Remote-User");
        std::env::set_var("XMAGE_PASSWORD_SIGNIN", "false");
        let cfg = ServerConfig::from_env();
        assert!(cfg.mail_configured);
        assert_eq!(cfg.oidc_issuer.as_deref(), Some("https://idp.example/.well-known/openid-configuration"));
        assert_eq!(cfg.oidc_name, "Pocket ID");
        assert_eq!(cfg.trusted_header.as_deref(), Some("Remote-User"));
        assert!(cfg.passwords_off);

        // Canonical XMAGE_PASSWORD_SIGNIN=true overrides fallback XMAGE_PASSWORDS_OFF=true
        std::env::set_var("XMAGE_PASSWORD_SIGNIN", "true");
        std::env::set_var("XMAGE_PASSWORDS_OFF", "true");
        assert!(!ServerConfig::from_env().passwords_off);

        // Canonical XMAGE_PASSWORD_SIGNIN supports "0" and "no"
        for off_val in ["0", "no"] {
            std::env::set_var("XMAGE_PASSWORD_SIGNIN", off_val);
            assert!(ServerConfig::from_env().passwords_off);
        }

        // Fallback env var names when canonical ones are unset
        for k in keys {
            std::env::remove_var(k);
        }
        std::env::set_var("XMAGE_MAIL_HOST", "legacy-smtp.example.com");
        std::env::set_var("XMAGE_OIDC_ISSUER", "https://legacy-idp.example/");
        std::env::set_var("XMAGE_OIDC_NAME", "Legacy OIDC");
        std::env::set_var("XMAGE_TRUSTED_HEADER", "X-Legacy-User");
        std::env::set_var("XMAGE_PASSWORDS_OFF", "true");
        let fallback = ServerConfig::from_env();
        assert!(fallback.mail_configured);
        assert_eq!(fallback.oidc_issuer.as_deref(), Some("https://legacy-idp.example/"));
        assert_eq!(fallback.oidc_name, "Legacy OIDC");
        assert_eq!(fallback.trusted_header.as_deref(), Some("X-Legacy-User"));
        assert!(fallback.passwords_off);
    }
}
