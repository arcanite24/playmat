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
use std::path::{Path, PathBuf};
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
const RESET_EMAIL_PER_HOUR: usize = 5;
const RESET_EMAIL_IP_PER_HOUR: usize = 10;
const CLIENT_ERROR_PER_HOUR: usize = 30;
const CLIENT_ERROR_MAX_BYTES: usize = 4096;
const FEEDBACK_MAX_TITLE_BYTES: usize = 200;
const FEEDBACK_MAX_KIND_BYTES: usize = 64;
const FEEDBACK_MAX_BODY_BYTES: usize = 4096;
const DELETE_TRIES_PER_HOUR: usize = 5;
const MAX_OAUTH_STATES: usize = 4096;
const MAX_MODERATION_MINUTES: i64 = 525_600;
/// Free sleeves (Mage.Web.Client stores/decks.ts SLEEVE_COLORS, Support.java FREE_SLEEVES).
const FREE_SLEEVES: &[&str] = &["#20302b", "#1f2a44", "#3b1f2b", "#4a2a17", "#2c2c2e", "#3e3a2a", "#24403f", "#5a2320"];
/// Free playmat cloths (Mage.Web.Client match/playmats.ts FREE_CLOTHS, Support.java FREE_CLOTHS).
const FREE_CLOTHS: &[&str] = &["green", "navy", "plum", "oxblood", "teal", "charcoal"];
pub const MAX_MAINTENANCE_MINUTES: i64 = 24 * 60;
const MAX_NOTICE_CHARS: usize = 300;
const DEFAULT_SUPPORT_GOAL_CENTS: i64 = 4000;
const DEFAULT_SUPPORT_COSTS: &str = "Server hosting, domain, and backups";
const TURNSTILE_VERIFY_URL: &str = "https://challenges.cloudflare.com/turnstile/v0/siteverify";
const TURNSTILE_TIMEOUT: Duration = Duration::from_secs(5);
const TURNSTILE_MISSING: &str = "Complete the check that you're a person first.";
const TURNSTILE_FAILED: &str = "The check that you're a person didn't pass. Try it again.";
const TURNSTILE_UNREACHABLE: &str =
    "The check that you're a person can't be confirmed right now. Try again in a minute.";
const DEFAULT_MAILGUN_BASE_URL: &str = "https://api.mailgun.net/v3";
const MAILGUN_TIMEOUT: Duration = Duration::from_secs(10);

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
    pub turnstile_verify_url: Option<String>,
    pub github_client_id: Option<String>,
    pub github_client_secret: Option<String>,
    pub github_repo: String,
    pub oidc_issuer: Option<String>,
    pub oidc_client_id: Option<String>,
    pub oidc_client_secret: Option<String>,
    pub oidc_name: String,
    pub oidc_only: bool,
    pub oidc_admin_group: Option<String>,
    pub oidc_scope: String,
    pub oidc_groups_claim: String,
    pub trusted_header: Option<String>,
    pub passwords_off: bool,
    pub discord_lobby_webhook: Option<String>,
    pub discord_staff_webhook: Option<String>,
    pub kofi_token: String,
    pub github_sponsors_secret: String,
    pub rust_engine_opt_in: bool,
    pub career_env_off: bool,
    pub access_mode: String,
    pub allowlist: Vec<String>,
    pub public_url: String,
    pub mail_configured: bool,
    pub mail_smtp_host: Option<String>,
    pub mail_smtp_port: Option<u16>,
    pub mail_user: Option<String>,
    pub mail_password: Option<String>,
    pub mail_from: Option<String>,
    pub mail_smtp_starttls: bool,
    pub mailgun_api_key: Option<String>,
    pub mailgun_domain: Option<String>,
    pub mailgun_base_url: Option<String>,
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
            turnstile_verify_url: None,
            github_client_id: None,
            github_client_secret: None,
            github_repo: String::new(),
            oidc_issuer: None,
            oidc_client_id: None,
            oidc_client_secret: None,
            oidc_name: "OIDC".into(),
            oidc_only: false,
            oidc_admin_group: None,
            oidc_scope: "openid profile email".into(),
            oidc_groups_claim: "groups".into(),
            trusted_header: None,
            passwords_off: false,
            discord_lobby_webhook: None,
            discord_staff_webhook: None,
            kofi_token: String::new(),
            github_sponsors_secret: String::new(),
            rust_engine_opt_in: true,
            career_env_off: false,
            access_mode: "open".into(),
            allowlist: Vec::new(),
            public_url: "http://localhost:5173".into(),
            mail_configured: false,
            mail_smtp_host: None,
            mail_smtp_port: None,
            mail_user: None,
            mail_password: None,
            mail_from: None,
            mail_smtp_starttls: false,
            mailgun_api_key: None,
            mailgun_domain: None,
            mailgun_base_url: None,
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
        let access_mode = match env("XMAGE_ACCESS").map(|v| v.to_ascii_lowercase()).as_deref() {
            Some("allowlist") => "allowlist".into(),
            _ => "open".into(),
        };
        let allowlist = env("XMAGE_ALLOWLIST").map(|v| parse_allowlist_env(&v)).unwrap_or_default();
        let mail_smtp_host = env("XMAGE_MAIL_SMTP_HOST").or_else(|| env("XMAGE_MAIL_HOST"));
        let mail_smtp_port = env("XMAGE_MAIL_SMTP_PORT").and_then(|v| v.parse::<u16>().ok());
        let mail_user = env("XMAGE_MAIL_USER");
        let mail_password = env("XMAGE_MAIL_PASSWORD");
        let mail_from = env("XMAGE_MAIL_FROM");
        let mail_smtp_starttls = env_bool("XMAGE_MAIL_SMTP_STARTTLS", false);
        let mailgun_api_key = env("XMAGE_MAILGUN_API_KEY");
        let mailgun_domain = env("XMAGE_MAILGUN_DOMAIN");
        let mailgun_base_url = env("XMAGE_MAILGUN_BASE_URL");
        let mail_configured = mail_smtp_host.is_some() || mailgun_api_key.is_some();
        let passwords_off = env("XMAGE_PASSWORD_SIGNIN")
            .map(|v| matches!(v.to_ascii_lowercase().as_str(), "false" | "0" | "no" | "off"))
            .unwrap_or_else(|| env_bool("XMAGE_PASSWORDS_OFF", false));
        let standalone = env("XMAGE_GATEWAY_JAVA_URL").is_some_and(|v| v.eq_ignore_ascii_case("none"));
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
            turnstile_verify_url: env("XMAGE_TURNSTILE_VERIFY_URL"),
            github_client_id: env("XMAGE_GITHUB_CLIENT_ID"),
            github_client_secret: env("XMAGE_GITHUB_CLIENT_SECRET"),
            github_repo: env("XMAGE_GITHUB_REPO").unwrap_or_default(),
            oidc_issuer: env("XMAGE_OIDC_DISCOVERY").or_else(|| env("XMAGE_OIDC_ISSUER")),
            oidc_client_id: env("XMAGE_OIDC_CLIENT_ID"),
            oidc_client_secret: env("XMAGE_OIDC_CLIENT_SECRET"),
            oidc_name: env("XMAGE_OIDC_LABEL").or_else(|| env("XMAGE_OIDC_NAME")).unwrap_or_else(|| "OIDC".into()),
            oidc_only: env_bool("XMAGE_OIDC_ONLY", false),
            oidc_admin_group: env("XMAGE_OIDC_ADMIN_GROUP"),
            oidc_scope: env("XMAGE_OIDC_SCOPE").unwrap_or_else(|| "openid profile email".into()),
            oidc_groups_claim: env("XMAGE_OIDC_GROUPS_CLAIM").unwrap_or_else(|| "groups".into()),
            trusted_header: env("XMAGE_AUTH_TRUSTED_HEADER").or_else(|| env("XMAGE_TRUSTED_HEADER")),
            passwords_off,
            discord_lobby_webhook: env("XMAGE_DISCORD_WEBHOOK"),
            discord_staff_webhook: env("XMAGE_DISCORD_STAFF_WEBHOOK"),
            kofi_token: env("XMAGE_KOFI_TOKEN").unwrap_or_default(),
            github_sponsors_secret: env("XMAGE_GITHUB_SPONSORS_SECRET").unwrap_or_default(),
            rust_engine_opt_in: if standalone { false } else { env_bool("XMAGE_RUST_OPT_IN", true) },
            career_env_off,
            access_mode,
            allowlist,
            public_url: env("XMAGE_PUBLIC_URL").unwrap_or_else(|| "http://localhost:5173".into()),
            mail_configured,
            mail_smtp_host,
            mail_smtp_port,
            mail_user,
            mail_password,
            mail_from,
            mail_smtp_starttls,
            mailgun_api_key,
            mailgun_domain,
            mailgun_base_url,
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
    oidc_admin: bool,
}

#[derive(Debug, Clone)]
struct OidcDiscovery {
    discovery_url: String,
    issuer: String,
    authorization_endpoint: String,
    token_endpoint: String,
    jwks_uri: Option<String>,
    userinfo_endpoint: Option<String>,
    end_session_endpoint: Option<String>,
    algs: Vec<String>,
    fetched_at: i64,
}

#[derive(Debug, Clone)]
struct OidcTokenEntry {
    raw: String,
    exp: i64,
    sub: String,
    admin: bool,
    expires_at: i64,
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
    nonce: Option<String>,
    resume_secret: Option<String>,
    verified_id: Option<String>,
    verified_login: Option<String>,
    verified_email: Option<String>,
    verified_email_verified: bool,
    verified_groups: Vec<String>,
    verified_id_token: Option<String>,
    verified_id_token_exp: i64,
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
    oidc_discovery: Option<OidcDiscovery>,
    oidc_jwks: Option<(Value, i64)>,
    oidc_token_refs: HashMap<String, OidcTokenEntry>,
    maintenance: Option<MaintenancePlan>,
    user_data: HashMap<String, Value>,
    access_mode: Option<String>,
    notice: Option<String>,
    muted_memory: HashMap<String, i64>,
    locked_memory: HashMap<String, i64>,
}

/// Optional callback returning cosmetic look JSON for a ranked bot display name.
pub type BotPersonaLookup = Arc<dyn Fn(&str) -> Option<Value> + Send + Sync>;

/// Process-wide session, auth, access, account, settings, and webhook manager.
pub struct SessionManager {
    pub config: ServerConfig,
    db_dir: Option<PathBuf>,
    accounts: SqlitePool,
    admin: SqlitePool,
    reports: SqlitePool,
    decks: SqlitePool,
    support: SqlitePool,
    career: std::sync::RwLock<Option<SqlitePool>>,
    bot_persona_lookup: std::sync::RwLock<Option<BotPersonaLookup>>,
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
     tier TEXT, from_name TEXT, message TEXT, is_public INTEGER NOT NULL DEFAULT 0, email_hash TEXT, \
     account TEXT COLLATE NOCASE, linked_by TEXT, received_at INTEGER NOT NULL, revoked INTEGER NOT NULL DEFAULT 0, \
     revoked_reason TEXT, sponsor_id INTEGER, UNIQUE(provider, provider_id))",
    "CREATE TABLE IF NOT EXISTS codes (account TEXT PRIMARY KEY COLLATE NOCASE, code TEXT NOT NULL UNIQUE, created_at INTEGER NOT NULL)",
    "CREATE TABLE IF NOT EXISTS perks (account TEXT NOT NULL COLLATE NOCASE, kind TEXT NOT NULL, item TEXT NOT NULL, \
     granted_at INTEGER NOT NULL, payment_id INTEGER, PRIMARY KEY(account, kind, item))",
    "CREATE TABLE IF NOT EXISTS notices (account TEXT PRIMARY KEY COLLATE NOCASE, payment_id INTEGER, at INTEGER NOT NULL)",
    "CREATE TABLE IF NOT EXISTS sponsorships (github_id INTEGER PRIMARY KEY, login TEXT, node_id TEXT, \
     monthly_cents INTEGER NOT NULL, tier TEXT, is_public INTEGER NOT NULL DEFAULT 0, active INTEGER NOT NULL, \
     since INTEGER NOT NULL, until INTEGER NOT NULL DEFAULT 0, account TEXT COLLATE NOCASE, \
     updated_at INTEGER NOT NULL)",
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

async fn open_existing_sqlite(path: &Path) -> Option<SqlitePool> {
    if !path.is_file() {
        return None;
    }
    let opts = SqliteConnectOptions::new().filename(path).create_if_missing(false).busy_timeout(Duration::from_secs(5));
    SqlitePoolOptions::new().max_connections(1).connect_with(opts).await.ok()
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
            db_dir: Some(db_dir.to_path_buf()),
            accounts,
            admin,
            reports,
            decks,
            support,
            career: std::sync::RwLock::new(career),
            bot_persona_lookup: std::sync::RwLock::new(None),
            live: Mutex::new(LiveState::default()),
        }))
    }

    pub async fn in_memory(config: ServerConfig) -> anyhow::Result<Arc<Self>> {
        Ok(Arc::new(Self {
            config,
            db_dir: None,
            accounts: open_memory(ACCOUNTS_SCHEMA).await?,
            admin: open_memory(ADMIN_SCHEMA).await?,
            reports: open_memory(REPORTS_SCHEMA).await?,
            decks: open_memory(DECKS_SCHEMA).await?,
            support: open_memory(SUPPORT_SCHEMA).await?,
            career: std::sync::RwLock::new(None),
            bot_persona_lookup: std::sync::RwLock::new(None),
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

    pub fn db_dir(&self) -> Option<&Path> {
        self.db_dir.as_deref()
    }

    pub fn set_career(&self, pool: SqlitePool) {
        *self.career.write().unwrap() = Some(pool);
    }

    pub fn set_bot_persona_lookup(&self, lookup: BotPersonaLookup) {
        *self.bot_persona_lookup.write().unwrap() = Some(lookup);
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

    pub fn session_user_by_id(&self, session_id: &str) -> Option<String> {
        let live = self.live.lock().unwrap();
        live.sessions.get(session_id).map(|s| s.info.user_name.clone())
    }

    pub async fn staff_rank_of_user(&self, user: &str) -> u8 {
        if user.eq_ignore_ascii_case("Admin") {
            return 3;
        }
        if !self.config.owner.is_empty() && user.eq_ignore_ascii_case(&self.config.owner) {
            return 3;
        }
        let role: Option<String> = sqlx::query_scalar("SELECT `role` FROM `admin_staff` WHERE `key` = ?")
            .bind(user.to_lowercase())
            .fetch_optional(&self.admin)
            .await
            .ok()
            .flatten();
        match role.as_deref() {
            Some("owner") => 3,
            Some("admin") => 2,
            Some("moderator") => 1,
            _ => 0,
        }
    }

    pub async fn require_staff_with_rank(&self, caller: &Caller, min_rank: u8) -> Result<(String, u8), Outcome> {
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
        Ok((actor, rank))
    }

    pub async fn check_moderation_target(
        &self,
        actor: &str,
        actor_rank: u8,
        target: &str,
        forbid_self: bool,
    ) -> Result<(), Outcome> {
        let target = target.trim();
        if target.is_empty() {
            return Err(Outcome::error(INVALID_PARAMS, "Target user is required"));
        }
        if forbid_self && target.eq_ignore_ascii_case(actor) {
            return Err(Outcome::error(INVALID_PARAMS, "You cannot lock or deactivate yourself"));
        }
        if !self.config.owner.is_empty() && target.eq_ignore_ascii_case(&self.config.owner) {
            return Err(Outcome::error(NOT_AUTHORIZED, "Cannot moderate the server owner"));
        }
        let target_rank = self.staff_rank_of_user(target).await;
        if target_rank >= actor_rank {
            return Err(Outcome::error(NOT_AUTHORIZED, "Cannot moderate a user with equal or higher staff role"));
        }
        Ok(())
    }

    pub async fn set_muted(&self, user: &str, minutes: i64) -> bool {
        let mins = minutes.clamp(0, MAX_MODERATION_MINUTES);
        let until = if mins > 0 { now_ms().saturating_add(mins.saturating_mul(60_000)) } else { 0 };
        self.live.lock().unwrap().muted_memory.insert(user.to_lowercase(), until);
        let ts = if until > 0 { Some(format_date(until)) } else { None };
        let _ = sqlx::query("UPDATE authorized_user SET chatLockedUntil = ? WHERE name = ?")
            .bind(ts)
            .bind(user)
            .execute(&self.accounts)
            .await;
        true
    }

    fn revoke_restore_tokens(&self, user: &str) {
        let now = now_ms();
        let mut live = self.live.lock().unwrap();
        live.restore_tokens.retain(|_, (u, exp)| *exp > now && !u.eq_ignore_ascii_case(user));
    }

    pub async fn set_locked(&self, user: &str, minutes: i64) -> bool {
        let now = now_ms();
        let mins = minutes.clamp(0, MAX_MODERATION_MINUTES);
        let until = if mins > 0 { now.saturating_add(mins.saturating_mul(60_000)) } else { 0 };
        self.live.lock().unwrap().locked_memory.insert(user.to_lowercase(), until);
        let ts = if until > 0 { Some(format_date(until)) } else { None };
        let _ = sqlx::query("UPDATE authorized_user SET lockedUntil = ? WHERE name = ?")
            .bind(ts)
            .bind(user)
            .execute(&self.accounts)
            .await;
        if until > now {
            self.revoke_restore_tokens(user);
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
            self.revoke_restore_tokens(user);
            let _ = sqlx::query("DELETE FROM remembered_login WHERE name = ?").bind(user).execute(&self.accounts).await;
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
        if !self.config.accounts || !caller.account {
            return None;
        }
        let user = caller.user.as_deref()?;
        if !self.config.owner.is_empty() && user.eq_ignore_ascii_case(&self.config.owner) {
            return Some(("owner", user.to_string()));
        }
        // Session signed in via OIDC with the configured admin group gets owner role for the session's life
        let is_oidc_admin = {
            let live = self.live.lock().unwrap();
            let sid = live.by_connection.get(&caller.connection).map(String::as_str).or(caller.session_id.as_deref());
            sid.and_then(|s| live.sessions.get(s)).is_some_and(|sess| sess.oidc_admin)
        };
        if is_oidc_admin {
            return Some(("owner", user.to_string()));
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

    pub(crate) async fn record_audit(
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
            "authSendTokenToEmail" => self.rpc_auth_send_token_to_email(caller, p).await,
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
            "oidcStart" => self.rpc_oidc_start().await,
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
        let _client_sid = p_str(params, 2);
        let restore_id = p_str(params, 3).trim().to_string();
        let remember_token = p_str(params, 6).trim().to_string();
        let id_token_ref = p_str(params, 7).trim().to_string();

        if raw_name.is_empty() && restore_id.is_empty() {
            return Outcome::error(INVALID_PARAMS, "userName is required");
        }
        if !password.is_empty() && restore_id.is_empty() && remember_token.is_empty() && self.config.oidc_only {
            return Outcome::error(INVALID_PARAMS, "Password sign-in is disabled; use OIDC");
        }

        let now = now_ms();
        let mut canonical_name: Option<String> = None;

        // 1. Trusted single sign-on proxy header
        if let Some(signed_on) = &caller.signed_on {
            if !raw_name.is_empty() && !signed_on.eq_ignore_ascii_case(&raw_name) {
                return Outcome::error(
                    INVALID_PARAMS,
                    format!("You are signed on as {signed_on}. Sign out of SSO to use another account."),
                );
            }
            canonical_name = Some(self.ensure_sso_account(signed_on).await);
        }
        // 2. Try restore token first; if expired or unknown (e.g. after a restart), fall through like Java Session.java.
        if canonical_name.is_none() && !restore_id.is_empty() {
            let restored = {
                let mut live = self.live.lock().unwrap();
                live.restore_tokens.get(&restore_id).filter(|(_, exp)| *exp > now).map(|(u, _)| u.clone()).or_else(
                    || {
                        live.restore_tokens.retain(|_, (_, exp)| *exp > now);
                        None
                    },
                )
            };
            if let Some(user) = restored {
                if raw_name.is_empty() || user.eq_ignore_ascii_case(&raw_name) {
                    canonical_name = Some(user);
                }
            }
        }
        // 3. Accounts enabled: try remember token, then fall through to password check.
        if canonical_name.is_none() && self.config.accounts {
            if !remember_token.is_empty() {
                canonical_name = self.verify_remember_token(&raw_name, &remember_token, now).await;
            }
            if canonical_name.is_none() {
                if password.is_empty() {
                    return Outcome::Result(Value::Bool(false));
                }
                if self.config.passwords_off || self.config.oidc_only {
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
                        canonical_name = Some(name);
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
        }
        // 4. Guest / no-accounts mode
        if canonical_name.is_none() && !self.config.accounts {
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
            canonical_name = Some(raw_name);
        }
        let Some(mut canonical_name) = canonical_name else {
            return Outcome::Result(Value::Bool(false));
        };
        // Check account existence, active flag, and lock status across ALL login paths when accounts are enabled.
        if self.config.accounts {
            match self.check_account_login_allowed(&canonical_name, now).await {
                Ok(db_name) => canonical_name = db_name,
                Err(msg) if msg.is_empty() => return Outcome::Result(Value::Bool(false)),
                Err(msg) => return Outcome::error(NOT_AUTHORIZED, msg),
            }
        }
        // Enforce allowlist mode for account logins (matching Java)
        if self.config.accounts
            && self.current_access_mode().await == "allowlist"
            && !self.is_allowlisted(&canonical_name).await
        {
            return Outcome::error(NOT_AUTHORIZED, "This server is allowlist only");
        }

        // Update lastConnection if account exists
        let _ = sqlx::query("UPDATE authorized_user SET lastConnection = ? WHERE name = ?")
            .bind(format_date(now))
            .bind(&canonical_name)
            .execute(&self.accounts)
            .await;

        let sid = self.establish_session(caller, canonical_name.clone(), false, self.config.accounts, now);
        if !id_token_ref.is_empty() {
            self.bind_oidc_token_ref(&sid, &canonical_name, &id_token_ref, now).await;
        }
        Outcome::Result(Value::Bool(true))
    }

    fn rpc_connect_admin(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let password = p_str(params, 0);
        let _client_sid = p_str(params, 1);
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
        self.establish_session(caller, "Admin".to_string(), true, false, now);
        Outcome::Result(Value::Bool(true))
    }

    fn establish_session(&self, caller: &Caller, user_name: String, admin: bool, account: bool, now: i64) -> String {
        let mut live = self.live.lock().unwrap();
        let key = user_name.to_lowercase();
        // Always generate a server-side UUID session ID so clients cannot collide with or overwrite live sessions.
        let mut sid = uuid::Uuid::new_v4().to_string();
        while live.sessions.contains_key(&sid) {
            sid = uuid::Uuid::new_v4().to_string();
        }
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
        live.sessions.insert(
            sid.clone(),
            ActiveSession { info, restore_token, oidc_token: None, oidc_exp: 0, oidc_admin: false },
        );
        sid
    }

    async fn bind_oidc_token_ref(&self, sid: &str, account: &str, token_ref: &str, now: i64) {
        let entry = {
            let mut live = self.live.lock().unwrap();
            live.oidc_token_refs.retain(|_, v| v.expires_at > now);
            live.oidc_token_refs.remove(token_ref)
        };
        let Some(token) = entry else {
            return;
        };
        let linked_sub: Option<String> = sqlx::query_scalar("SELECT `sub` FROM `oidc_link` WHERE `account` = ?")
            .bind(account)
            .fetch_optional(&self.admin)
            .await
            .ok()
            .flatten();
        if linked_sub.as_deref() != Some(token.sub.as_str()) {
            return;
        }
        {
            let mut live = self.live.lock().unwrap();
            if let Some(sess) = live.sessions.get_mut(sid) {
                if !token.raw.is_empty() {
                    sess.oidc_token = Some(token.raw.clone());
                    sess.oidc_exp = token.exp;
                }
                sess.oidc_admin = token.admin;
            }
        }
        if !token.raw.is_empty() {
            let _ = sqlx::query("UPDATE `oidc_link` SET `lastToken` = ?, `lastTokenExp` = ? WHERE `sub` = ?")
                .bind(&token.raw)
                .bind(token.exp)
                .bind(&token.sub)
                .execute(&self.admin)
                .await;
        }
    }

    fn rpc_session_get_restore_token(&self, caller: &Caller, _params: &[Value]) -> Outcome {
        let live = self.live.lock().unwrap();
        let sid = live.by_connection.get(&caller.connection);
        if let Some(sess) = sid.and_then(|s| live.sessions.get(s)) {
            return Outcome::Result(Value::String(sess.restore_token.clone()));
        }
        Outcome::error(NOT_AUTHORIZED, "Log in before asking for a restore token")
    }

    fn rpc_session_user_name(&self, caller: &Caller, _params: &[Value]) -> Outcome {
        let live = self.live.lock().unwrap();
        let sid = live.by_connection.get(&caller.connection);
        if let Some(sess) = sid.and_then(|s| live.sessions.get(s)) {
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
        if self.config.oidc_only || self.config.passwords_off {
            return Outcome::error(NOT_AUTHORIZED, "Password registration is disabled");
        }
        let name = p_str(params, 1).trim().to_string();
        let mut password = p_str(params, 2).to_string();
        let email = p_str(params, 3).trim().to_string();
        let invite_code = p_opt_str(params, 4);
        let turnstile = p_opt_str(params, 5);

        let now = now_ms();
        if !self.take_rate_slot(&format!("register:{}", caller.ip), now, REGISTER_PER_HOUR) {
            return Outcome::error(RATE_LIMITED, "Too many registrations from this address. Try again later.");
        }
        if let Err(problem) = self.verify_turnstile(turnstile.as_deref(), &caller.ip).await {
            return Outcome::error(INVALID_PARAMS, problem);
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

        // Check invite / allowlist policy without consuming the invite before insert succeeds
        let reg_open = self.setting_value("registration").await.unwrap_or_else(|| "open".into()) == "open";
        let allowlist_mode = self.current_access_mode().await == "allowlist";
        let is_owner = !self.config.owner.is_empty() && name.eq_ignore_ascii_case(&self.config.owner);
        let mut pending_invite: Option<String> = None;
        if (!reg_open || allowlist_mode) && !is_owner {
            let listed = self.is_listed_name_or_email(&name, &email).await;
            if !listed {
                let Some(code) = invite_code.as_deref().filter(|c| !c.is_empty()) else {
                    return Outcome::error(INVALID_PARAMS, "An invite code or allowlist entry is required");
                };
                if let Err(reason) = self.check_invite(code, now).await {
                    return Outcome::error(INVALID_PARAMS, reason);
                }
                pending_invite = Some(code.to_string());
            }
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

        if let Some(code) = pending_invite {
            if let Err(reason) = self.consume_invite(&code, &name, now).await {
                let _ =
                    sqlx::query("DELETE FROM authorized_user WHERE name = ?").bind(&name).execute(&self.accounts).await;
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
        Outcome::Result(Value::Bool(true))
    }

    async fn rpc_auth_send_token_to_email(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let email = p_str(params, 1).trim().to_string();
        if email.is_empty() {
            return Outcome::error(INVALID_PARAMS, "Email is required");
        }
        let now = now_ms();
        let ip_ok = self.take_rate_slot(&format!("reset_ip:{}", caller.ip), now, RESET_EMAIL_IP_PER_HOUR);
        let email_ok = self.take_rate_slot(&format!("reset_email:{}", email.to_lowercase()), now, RESET_EMAIL_PER_HOUR);
        if !ip_ok || !email_ok {
            return Outcome::error(RATE_LIMITED, "Too many reset requests. Try again later.");
        }
        if let Ok(Some(name)) = sqlx::query_scalar::<_, String>("SELECT name FROM authorized_user WHERE email = ?")
            .bind(&email)
            .fetch_optional(&self.accounts)
            .await
        {
            let code = random_six_digits();
            self.live.lock().unwrap().reset_codes.insert(
                email.to_lowercase(),
                CodeEntry { code: code.clone(), email: name.clone(), expires_at: now_ms() + CODE_TTL_MS, tries: 0 },
            );
            let server = self.config.server_name.trim();
            let subject = if server.is_empty() {
                "Password reset code".to_string()
            } else {
                format!("Password reset code for {server}")
            };
            let body = format!(
                "Use this code to reset {name}'s password: {code}\n\
                 It works for {} minutes and {MAX_CODE_TRIES} tries. If you didn't ask for it, ignore this email.",
                CODE_TTL_MS / 60_000
            );
            if let Err(err) = self.send_email(&email, &subject, &body).await {
                warn!("authSendTokenToEmail SMTP delivery failed for {name}: {err}");
            }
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
        // Password change revokes remembered logins, restore tokens, and active sessions
        self.revoke_restore_tokens(&account_name);
        let _ = sqlx::query("DELETE FROM remembered_login WHERE name = ?")
            .bind(&account_name)
            .execute(&self.accounts)
            .await;
        self.evict_user(&account_name, 4000, "passwordReset");
        Outcome::Result(Value::Bool(true))
    }

    fn rpc_disconnect_session(&self, caller: &Caller, _params: &[Value]) -> Outcome {
        let mut live = self.live.lock().unwrap();
        let sid = live.by_connection.remove(&caller.connection);
        if let Some(sid) = sid {
            if let Some(sess) = live.sessions.remove(&sid) {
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
        let end_session = match self.fetch_oidc_discovery().await {
            Ok(disc) => match disc.end_session_endpoint {
                Some(ep) => ep,
                None => return Outcome::Result(Value::Null),
            },
            Err(_) => {
                if issuer.contains(".well-known/openid-configuration") {
                    return Outcome::Result(Value::Null);
                }
                let fallback = format!("{}/logout", issuer.trim_end_matches('/'));
                if !is_safe_oidc_url(&fallback) {
                    return Outcome::Result(Value::Null);
                }
                fallback
            }
        };
        let state = random_hex(16);
        let sep = if end_session.contains('?') { '&' } else { '?' };
        let client_part = self
            .config
            .oidc_client_id
            .as_deref()
            .map(|cid| format!("&client_id={}", url_encode(cid)))
            .unwrap_or_default();
        let url = format!(
            "{end_session}{sep}id_token_hint={}{client_part}&post_logout_redirect_uri={}&state={state}",
            url_encode(&raw),
            url_encode(&self.config.public_url),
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
        let Some(user) = self.session_user(caller) else {
            return Outcome::error(NOT_AUTHORIZED, "Log in first");
        };
        let now = now_ms();
        if !self.take_rate_slot(&format!("feedback:{}", user.to_lowercase()), now, FEEDBACK_PER_HOUR) {
            return Outcome::error(RATE_LIMITED, "Thanks! That's plenty for now. Try again in an hour.");
        }
        let title = truncate_utf8(p_str(params, 2), FEEDBACK_MAX_TITLE_BYTES);
        let kind = truncate_utf8(p_str(params, 3), FEEDBACK_MAX_KIND_BYTES);
        let message = truncate_utf8(p_str(params, 4), FEEDBACK_MAX_BODY_BYTES);
        let context = truncate_utf8(p_str(params, 5), FEEDBACK_MAX_BODY_BYTES);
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
        if let (Some(k), Some(secret)) = (&self.config.turnstile_site_key, &self.config.turnstile_secret) {
            if !k.trim().is_empty() && !secret.trim().is_empty() {
                obj.insert("turnstileSiteKey".into(), json!(k));
            }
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
        if let Ok(v) = std::env::var("XMAGE_IMAGE_VERSION") {
            let trimmed = v.trim();
            if !trimmed.is_empty() {
                obj.insert("version".into(), json!(trimmed));
            }
        }
        let server_commit =
            std::env::var("XMAGE_COMMIT").ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).or_else(|| {
                std::fs::read_to_string(".commit")
                    .ok()
                    .map(|s| s.trim().to_string())
                    .filter(|s| (7..=64).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_hexdigit()))
            });
        if let Some(c) = server_commit {
            obj.insert("commit".into(), json!(c));
        }
        Outcome::Result(Value::Object(obj))
    }

    async fn rpc_deck_share_set(&self, caller: &Caller, params: &[Value]) -> Outcome {
        let Some(owner) = self.session_user(caller) else {
            return Outcome::error(NOT_AUTHORIZED, "Sign in first");
        };
        if self.setting_value("sharedDecks").await.unwrap_or_else(|| "on".into()) == "off" {
            return Outcome::error(INVALID_PARAMS, "Shared decks are disabled on this server");
        }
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
        if self.setting_value("sharedDecks").await.unwrap_or_else(|| "on".into()) == "off" {
            return Outcome::error(INVALID_PARAMS, "Shared decks are disabled on this server");
        }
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
        if self.setting_value("sharedDecks").await.unwrap_or_else(|| "on".into()) == "off" {
            return Outcome::error(INVALID_PARAMS, "Shared decks are disabled on this server");
        }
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
        let message =
            truncate_utf8(report.get("message").and_then(Value::as_str).unwrap_or("").trim(), CLIENT_ERROR_MAX_BYTES);
        if message.is_empty() {
            return Outcome::Result(Value::Bool(false));
        }
        let now = now_ms();
        if !self.take_rate_slot(&format!("client_err:{}", caller.ip), now, CLIENT_ERROR_PER_HOUR) {
            return Outcome::error(RATE_LIMITED, "Too many error reports from this address. Try again later.");
        }
        let source =
            truncate_utf8(report.get("source").and_then(Value::as_str).unwrap_or("client"), CLIENT_ERROR_MAX_BYTES);
        let path = truncate_utf8(report.get("path").and_then(Value::as_str).unwrap_or(""), CLIENT_ERROR_MAX_BYTES);
        let stack = truncate_utf8(report.get("stack").and_then(Value::as_str).unwrap_or(""), CLIENT_ERROR_MAX_BYTES);
        let app_version =
            truncate_utf8(report.get("appVersion").and_then(Value::as_str).unwrap_or(""), CLIENT_ERROR_MAX_BYTES);
        let user_agent =
            truncate_utf8(report.get("userAgent").and_then(Value::as_str).unwrap_or(""), CLIENT_ERROR_MAX_BYTES);
        let context =
            truncate_utf8(report.get("context").and_then(Value::as_str).unwrap_or(""), CLIENT_ERROR_MAX_BYTES);
        let fp = sha256_hex(format!("{source}|{path}|{message}").as_bytes());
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
        self.live.lock().unwrap().email_codes.insert(
            name.to_lowercase(),
            CodeEntry { code: code.clone(), email: email.clone(), expires_at: now + CODE_TTL_MS, tries: 0 },
        );
        let server = self.config.server_name.trim();
        let subject = if server.is_empty() {
            "Confirm your email".to_string()
        } else {
            format!("Confirm your email on {server}")
        };
        let body = format!(
            "To confirm this is {name}'s email address, enter this code under Settings, Account: {code}\n\
             It works for {} minutes and {MAX_CODE_TRIES} tries.",
            CODE_TTL_MS / 60_000
        );
        if let Err(err) = self.send_email(&email, &subject, &body).await {
            warn!("accountEmailVerifyStart SMTP delivery failed for {name}: {err}");
            if !self.config.test_mode {
                return Outcome::error(INTERNAL_ERROR, "The server couldn't send the email. Try again later.");
            }
        }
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
            "oidcIssuer": self
                .live
                .lock()
                .unwrap()
                .oidc_discovery
                .as_ref()
                .map(|d| d.issuer.clone())
                .or_else(|| self.config.oidc_issuer.clone())
                .unwrap_or_default(),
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

    fn insert_oauth_state(&self, state: String, entry: OAuthState, now: i64) -> Result<(), Outcome> {
        let mut live = self.live.lock().unwrap();
        live.oauth_states.retain(|_, s| now - s.created_at < CODE_TTL_MS);
        if live.oauth_states.len() >= MAX_OAUTH_STATES {
            return Err(Outcome::error(RATE_LIMITED, "Too many pending sign-ins. Try again shortly."));
        }
        live.oauth_states.insert(state, entry);
        Ok(())
    }

    fn rpc_github_start(&self) -> Outcome {
        if self.config.passwords_off || self.config.oidc_only {
            return Outcome::error(NOT_AUTHORIZED, "GitHub sign-in is disabled");
        }
        let Some(client_id) = &self.config.github_client_id else {
            return Outcome::error(INVALID_PARAMS, "GitHub sign-in is not configured");
        };
        let state = random_hex(16);
        let now = now_ms();
        if let Err(o) = self.insert_oauth_state(
            state.clone(),
            OAuthState {
                provider: "github".into(),
                created_at: now,
                nonce: None,
                resume_secret: None,
                verified_id: None,
                verified_login: None,
                verified_email: None,
                verified_email_verified: false,
                verified_groups: Vec::new(),
                verified_id_token: None,
                verified_id_token_exp: 0,
            },
            now,
        ) {
            return o;
        }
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
        let now = now_ms();
        enum GhSnap {
            Cached { gh_id: i64, login: String, email: String, resume_secret: Option<String> },
            Pending,
        }
        let snap = {
            let live = self.live.lock().unwrap();
            let Some(st) = live.oauth_states.get(state) else {
                return Outcome::error(INVALID_PARAMS, "GitHub sign-in session expired. Try again.");
            };
            if st.provider != "github" || now - st.created_at >= CODE_TTL_MS {
                return Outcome::error(INVALID_PARAMS, "GitHub sign-in session expired. Try again.");
            }
            if let Some(id_str) = &st.verified_id {
                let Ok(gh_id) = id_str.parse::<i64>() else {
                    return Outcome::error(INVALID_PARAMS, "GitHub sign-in session expired. Try again.");
                };
                GhSnap::Cached {
                    gh_id,
                    login: st.verified_login.clone().unwrap_or_default(),
                    email: st.verified_email.clone().unwrap_or_default(),
                    resume_secret: st.resume_secret.clone(),
                }
            } else {
                GhSnap::Pending
            }
        };
        let (gh_id, login, email, resume_for_client) = match snap {
            GhSnap::Cached { gh_id, login, email, resume_secret } => {
                if let Some(expected_resume) = &resume_secret {
                    if !ct_eq(expected_resume.as_bytes(), code.as_bytes()) {
                        return Outcome::error(INVALID_PARAMS, "GitHub sign-in session expired. Try again.");
                    }
                }
                (gh_id, login, email, resume_secret)
            }
            GhSnap::Pending => {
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
                    self.live.lock().unwrap().oauth_states.remove(state);
                    return Outcome::error(INVALID_PARAMS, "GitHub authorization code rejected");
                };
                let user_res = client
                    .get("https://api.github.com/user")
                    .header("User-Agent", "playmat-gateway")
                    .bearer_auth(access_token)
                    .send()
                    .await;
                let Ok(uresp) = user_res else {
                    self.live.lock().unwrap().oauth_states.remove(state);
                    return Outcome::error(INTERNAL_ERROR, "Could not fetch GitHub profile");
                };
                let profile_text = uresp.text().await.unwrap_or_default();
                let profile: Value = serde_json::from_str(&profile_text).unwrap_or(Value::Null);
                let gh_id = profile.get("id").and_then(Value::as_i64).unwrap_or(0);
                let login = profile.get("login").and_then(Value::as_str).unwrap_or("").to_string();
                let email = profile.get("email").and_then(Value::as_str).unwrap_or("").to_string();
                if gh_id == 0 || login.is_empty() {
                    self.live.lock().unwrap().oauth_states.remove(state);
                    return Outcome::error(INVALID_PARAMS, "GitHub profile incomplete");
                }
                let resume = random_hex(16);
                {
                    let mut live = self.live.lock().unwrap();
                    if let Some(st) = live.oauth_states.get_mut(state) {
                        st.verified_id = Some(gh_id.to_string());
                        st.verified_login = Some(login.clone());
                        st.verified_email = Some(email.clone());
                        st.resume_secret = Some(resume.clone());
                    }
                }
                (gh_id, login, email, Some(resume))
            }
        };
        let mut outcome = self.finish_external_link("github", gh_id, &login, &email, chosen_name.as_deref()).await;
        let consume_state = match &mut outcome {
            Outcome::Result(Value::Object(map)) => {
                if map.contains_key("userName") {
                    true
                } else {
                    if let Some(resume) = resume_for_client {
                        map.entry("resume").or_insert_with(|| json!(resume));
                    }
                    false
                }
            }
            _ => true,
        };
        if consume_state {
            self.live.lock().unwrap().oauth_states.remove(state);
        }
        outcome
    }

    fn oidc_discovery_url(&self) -> Option<String> {
        let issuer = self.config.oidc_issuer.as_deref()?.trim();
        if issuer.is_empty() {
            return None;
        }
        if issuer.contains(".well-known/openid-configuration") {
            Some(issuer.to_string())
        } else {
            Some(format!("{}/.well-known/openid-configuration", issuer.trim_end_matches('/')))
        }
    }

    fn oidc_authorization_scope(&self) -> String {
        let base = self.config.oidc_scope.trim();
        let base = if base.is_empty() { "openid profile email" } else { base };
        let needs_groups = self.config.oidc_admin_group.as_deref().is_some_and(|g| !g.trim().is_empty());
        if needs_groups && !base.split_whitespace().any(|w| w.eq_ignore_ascii_case("groups")) {
            format!("{base} groups")
        } else {
            base.to_string()
        }
    }

    fn oidc_matches_admin_group(&self, groups: &[String]) -> bool {
        let Some(admin_group) = self.config.oidc_admin_group.as_deref().map(str::trim).filter(|g| !g.is_empty()) else {
            return false;
        };
        groups.iter().any(|g| g.trim().eq_ignore_ascii_case(admin_group))
    }

    async fn fetch_oidc_discovery(&self) -> Result<OidcDiscovery, String> {
        const DISCOVERY_TTL_MS: i64 = 24 * 60 * 60 * 1000;
        let Some(url) = self.oidc_discovery_url() else {
            return Err("OIDC discovery URL is not configured".into());
        };
        let now = now_ms();
        {
            let live = self.live.lock().unwrap();
            if let Some(cached) = &live.oidc_discovery {
                if cached.discovery_url == url && now - cached.fetched_at < DISCOVERY_TTL_MS {
                    return Ok(cached.clone());
                }
            }
        }
        let client = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(5))
            .timeout(Duration::from_secs(10))
            .build()
            .map_err(|e| format!("HTTP client error: {e}"))?;
        let resp = client
            .get(&url)
            .header("Accept", "application/json")
            .header("User-Agent", "playmat-gateway")
            .send()
            .await
            .map_err(|e| format!("Could not fetch OIDC discovery document: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("OIDC discovery endpoint returned HTTP {}", resp.status().as_u16()));
        }
        let body = resp.text().await.map_err(|e| format!("Could not read OIDC discovery response: {e}"))?;
        let doc: Value = serde_json::from_str(&body).map_err(|e| format!("Invalid OIDC discovery JSON: {e}"))?;
        let issuer = doc.get("issuer").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty());
        let auth_ep = doc
            .get("authorization_endpoint")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|ep| resolve_oidc_endpoint(&url, ep));
        let token_ep = doc
            .get("token_endpoint")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|ep| resolve_oidc_endpoint(&url, ep));
        let (Some(issuer), Some(authorization_endpoint), Some(token_endpoint)) = (issuer, auth_ep, token_ep) else {
            return Err("OIDC discovery document is missing required endpoints".into());
        };
        let jwks_uri = doc
            .get("jwks_uri")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|ep| resolve_oidc_endpoint(&url, ep));
        let userinfo_endpoint = doc
            .get("userinfo_endpoint")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|ep| resolve_oidc_endpoint(&url, ep));
        let end_session_endpoint = doc
            .get("end_session_endpoint")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|ep| resolve_oidc_endpoint(&url, ep));
        for ep in [
            Some(authorization_endpoint.as_str()),
            Some(token_endpoint.as_str()),
            jwks_uri.as_deref(),
            userinfo_endpoint.as_deref(),
            end_session_endpoint.as_deref(),
        ]
        .into_iter()
        .flatten()
        {
            if !is_safe_oidc_url(ep) {
                return Err("OIDC discovery endpoint must use https:// (or http://localhost)".into());
            }
        }
        let algs = doc
            .get("id_token_signing_alg_values_supported")
            .and_then(Value::as_array)
            .map(|arr| arr.iter().filter_map(Value::as_str).map(str::to_string).collect())
            .unwrap_or_default();
        let disc = OidcDiscovery {
            discovery_url: url,
            issuer: issuer.to_string(),
            authorization_endpoint,
            token_endpoint,
            jwks_uri,
            userinfo_endpoint,
            end_session_endpoint,
            algs,
            fetched_at: now,
        };
        self.live.lock().unwrap().oidc_discovery = Some(disc.clone());
        Ok(disc)
    }

    async fn fetch_oidc_jwks(
        &self,
        client: &reqwest::Client,
        jwks_uri: &str,
        force_refresh: bool,
    ) -> Result<Value, String> {
        const JWKS_TTL_MS: i64 = 24 * 60 * 60 * 1000;
        const JWKS_REFRESH_COOLDOWN_MS: i64 = 60 * 1000;
        let now = now_ms();
        {
            let live = self.live.lock().unwrap();
            if let Some((jwks, fetched_at)) = &live.oidc_jwks {
                let age = now - *fetched_at;
                if (!force_refresh && age < JWKS_TTL_MS) || (force_refresh && age < JWKS_REFRESH_COOLDOWN_MS) {
                    return Ok(jwks.clone());
                }
            }
        }
        let resp = client
            .get(jwks_uri)
            .header("Accept", "application/json")
            .header("User-Agent", "playmat-gateway")
            .send()
            .await
            .map_err(|e| format!("Could not fetch OIDC JWKS: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("OIDC JWKS endpoint returned HTTP {}", resp.status().as_u16()));
        }
        let body = resp.text().await.map_err(|e| format!("Could not read OIDC JWKS: {e}"))?;
        let jwks: Value = serde_json::from_str(&body).map_err(|e| format!("Invalid OIDC JWKS JSON: {e}"))?;
        self.live.lock().unwrap().oidc_jwks = Some((jwks.clone(), now));
        Ok(jwks)
    }

    async fn rpc_oidc_start(&self) -> Outcome {
        let (Some(issuer), Some(client_id)) = (&self.config.oidc_issuer, &self.config.oidc_client_id) else {
            return Outcome::error(INVALID_PARAMS, "OIDC sign-in is not configured");
        };
        let auth_endpoint = match self.fetch_oidc_discovery().await {
            Ok(disc) => disc.authorization_endpoint,
            Err(err) => {
                if self.config.oidc_client_secret.is_some() || issuer.contains(".well-known/openid-configuration") {
                    return Outcome::error(
                        INTERNAL_ERROR,
                        format!("{} cannot be reached right now: {err}", self.config.oidc_name),
                    );
                }
                let fallback = format!("{}/authorize", issuer.trim_end_matches('/'));
                if !is_safe_oidc_url(&fallback) {
                    return Outcome::error(INVALID_PARAMS, "OIDC issuer must use https:// (or http://localhost)");
                }
                fallback
            }
        };
        let state = random_hex(16);
        let nonce = random_hex(16);
        let now = now_ms();
        if let Err(o) = self.insert_oauth_state(
            state.clone(),
            OAuthState {
                provider: "oidc".into(),
                created_at: now,
                nonce: Some(nonce.clone()),
                resume_secret: None,
                verified_id: None,
                verified_login: None,
                verified_email: None,
                verified_email_verified: false,
                verified_groups: Vec::new(),
                verified_id_token: None,
                verified_id_token_exp: 0,
            },
            now,
        ) {
            return o;
        }
        let redirect = format!("{}/auth/oidc", self.config.public_url.trim_end_matches('/'));
        let scope = self.oidc_authorization_scope();
        let sep = if auth_endpoint.contains('?') { '&' } else { '?' };
        let url = format!(
            "{auth_endpoint}{sep}client_id={}&response_type=code&scope={}&redirect_uri={}&state={state}&nonce={nonce}",
            url_encode(client_id),
            url_encode(&scope),
            url_encode(&redirect),
        );
        Outcome::Result(Value::String(url))
    }

    async fn rpc_oidc_finish(&self, params: &[Value]) -> Outcome {
        let state = p_str(params, 0).trim();
        let code = p_str(params, 1).trim();
        let chosen_name = p_opt_str(params, 2);
        let now = now_ms();

        enum StateSnap {
            Cached {
                sub: String,
                display: String,
                email: String,
                email_verified: bool,
                groups: Vec<String>,
                id_token: Option<String>,
                id_token_exp: i64,
                resume_secret: Option<String>,
            },
            Pending {
                nonce: Option<String>,
            },
        }

        let snap = {
            let live = self.live.lock().unwrap();
            let Some(st) = live.oauth_states.get(state) else {
                return Outcome::error(INVALID_PARAMS, "OIDC sign-in session expired. Try again.");
            };
            if st.provider != "oidc" || now - st.created_at >= CODE_TTL_MS {
                return Outcome::error(INVALID_PARAMS, "OIDC sign-in session expired. Try again.");
            }
            if let Some(sub) = &st.verified_id {
                StateSnap::Cached {
                    sub: sub.clone(),
                    display: st.verified_login.clone().unwrap_or_default(),
                    email: st.verified_email.clone().unwrap_or_default(),
                    email_verified: st.verified_email_verified,
                    groups: st.verified_groups.clone(),
                    id_token: st.verified_id_token.clone(),
                    id_token_exp: st.verified_id_token_exp,
                    resume_secret: st.resume_secret.clone(),
                }
            } else {
                StateSnap::Pending { nonce: st.nonce.clone() }
            }
        };

        let (sub, display, email, email_verified, groups, id_token_raw, id_token_exp) = match snap {
            StateSnap::Cached {
                sub,
                display,
                email,
                email_verified,
                groups,
                id_token,
                id_token_exp,
                resume_secret,
            } => {
                if let Some(expected_resume) = resume_secret {
                    if !ct_eq(expected_resume.as_bytes(), code.as_bytes()) {
                        return Outcome::error(INVALID_PARAMS, "OIDC sign-in session expired. Try again.");
                    }
                }
                (sub, display, email, email_verified, groups, id_token, id_token_exp)
            }
            StateSnap::Pending { nonce } => {
                let pending_res: Result<_, Outcome> = async {
                    let (Some(client_id), Some(_issuer)) = (&self.config.oidc_client_id, &self.config.oidc_issuer)
                    else {
                        return Err(Outcome::error(
                            INVALID_PARAMS,
                            "OIDC token exchange requires configured discovery endpoint",
                        ));
                    };
                    if code.is_empty() {
                        return Err(Outcome::error(INVALID_PARAMS, "OIDC authorization code is required"));
                    }
                    let discovery = match self.fetch_oidc_discovery().await {
                        Ok(d) => d,
                        Err(e) => return Err(Outcome::error(INTERNAL_ERROR, e)),
                    };
                    let client = match reqwest::Client::builder()
                        .connect_timeout(Duration::from_secs(5))
                        .timeout(Duration::from_secs(10))
                        .build()
                    {
                        Ok(c) => c,
                        Err(e) => return Err(Outcome::error(INTERNAL_ERROR, format!("HTTP client error: {e}"))),
                    };

                    // 1. Exchange authorization code at token_endpoint
                    let redirect = format!("{}/auth/oidc", self.config.public_url.trim_end_matches('/'));
                    let mut form = format!(
                        "grant_type=authorization_code&code={}&redirect_uri={}&client_id={}",
                        url_encode(code),
                        url_encode(&redirect),
                        url_encode(client_id),
                    );
                    if let Some(secret) = self.config.oidc_client_secret.as_deref().filter(|s| !s.is_empty()) {
                        form.push_str("&client_secret=");
                        form.push_str(&url_encode(secret));
                    }
                    let tok_res = client
                        .post(&discovery.token_endpoint)
                        .header("Accept", "application/json")
                        .header("Content-Type", "application/x-www-form-urlencoded")
                        .header("User-Agent", "playmat-gateway")
                        .body(form)
                        .send()
                        .await;
                    let Ok(tok_resp) = tok_res else {
                        return Err(Outcome::error(INTERNAL_ERROR, "Could not reach OIDC token endpoint"));
                    };
                    if !tok_resp.status().is_success() {
                        return Err(Outcome::error(INVALID_PARAMS, "OIDC authorization code rejected"));
                    }
                    let tok_text = tok_resp.text().await.unwrap_or_default();
                    let tok_json: Value = serde_json::from_str(&tok_text).unwrap_or(Value::Null);
                    if tok_json.get("error").is_some() {
                        return Err(Outcome::error(INVALID_PARAMS, "OIDC authorization code rejected"));
                    }
                    let id_token =
                        tok_json.get("id_token").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty());
                    let access_token =
                        tok_json.get("access_token").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty());

                    // 2. Extract and verify claims from ID token (and/or userinfo_endpoint fallback)
                    let mut sub = String::new();
                    let mut email = String::new();
                    let mut email_verified = false;
                    let mut preferred_username = String::new();
                    let mut full_name = String::new();
                    let mut groups: Vec<String> = Vec::new();
                    let mut exp_secs: i64 = 0;

                    if let Some(raw_jwt) = id_token {
                        let (header, claims, signing_input, sig_bytes) = match parse_jwt_parts(raw_jwt) {
                            Ok(v) => v,
                            Err(e) => return Err(Outcome::error(INVALID_PARAMS, e)),
                        };
                        let alg = header.get("alg").and_then(Value::as_str).unwrap_or("");
                        if alg.is_empty() || alg.eq_ignore_ascii_case("none") || alg.starts_with("HS") {
                            return Err(Outcome::error(INVALID_PARAMS, "OIDC ID token uses an unsupported algorithm"));
                        }
                        if !discovery.algs.is_empty() && !discovery.algs.iter().any(|a| a == alg) {
                            return Err(Outcome::error(
                                INVALID_PARAMS,
                                "OIDC ID token algorithm is not advertised by provider",
                            ));
                        }
                        let Some(jwks_uri) = &discovery.jwks_uri else {
                            return Err(Outcome::error(INVALID_PARAMS, "OIDC discovery document is missing jwks_uri"));
                        };
                        let kid = header.get("kid").and_then(Value::as_str);
                        let mut jwks = match self.fetch_oidc_jwks(&client, jwks_uri, false).await {
                            Ok(j) => j,
                            Err(e) => return Err(Outcome::error(INTERNAL_ERROR, e)),
                        };
                        let mut verified = verify_jws_with_jwks(alg, kid, &signing_input, &sig_bytes, &jwks);
                        if !verified && kid.is_some() {
                            if let Ok(fresh) = self.fetch_oidc_jwks(&client, jwks_uri, true).await {
                                jwks = fresh;
                                verified = verify_jws_with_jwks(alg, kid, &signing_input, &sig_bytes, &jwks);
                            }
                        }
                        if !verified {
                            return Err(Outcome::error(INVALID_PARAMS, "OIDC ID token signature verification failed"));
                        }
                        // Validate standard OIDC claims
                        let iss = claims.get("iss").and_then(Value::as_str).unwrap_or("");
                        if iss.trim_end_matches('/') != discovery.issuer.trim_end_matches('/') {
                            return Err(Outcome::error(INVALID_PARAMS, "OIDC ID token issuer mismatch"));
                        }
                        let aud_ok = match claims.get("aud") {
                            Some(Value::String(a)) => a == client_id,
                            Some(Value::Array(arr)) => arr.iter().any(|v| v.as_str() == Some(client_id.as_str())),
                            _ => false,
                        };
                        if !aud_ok {
                            return Err(Outcome::error(INVALID_PARAMS, "OIDC ID token audience mismatch"));
                        }
                        exp_secs = claims.get("exp").and_then(Value::as_i64).unwrap_or(0);
                        if exp_secs <= 0 || exp_secs * 1000 <= now - 60_000 {
                            return Err(Outcome::error(INVALID_PARAMS, "OIDC ID token has expired"));
                        }
                        if let Some(expected_nonce) = nonce.as_deref().filter(|n| !n.is_empty()) {
                            let got_nonce = claims.get("nonce").and_then(Value::as_str).unwrap_or("");
                            if !ct_eq(got_nonce.as_bytes(), expected_nonce.as_bytes()) {
                                return Err(Outcome::error(INVALID_PARAMS, "OIDC ID token nonce mismatch"));
                            }
                        }
                        sub = claims.get("sub").and_then(Value::as_str).unwrap_or("").trim().to_string();
                        email = claims.get("email").and_then(Value::as_str).unwrap_or("").trim().to_string();
                        email_verified = claims.get("email_verified").and_then(Value::as_bool).unwrap_or(false);
                        preferred_username =
                            claims.get("preferred_username").and_then(Value::as_str).unwrap_or("").trim().to_string();
                        full_name = claims.get("name").and_then(Value::as_str).unwrap_or("").trim().to_string();
                        groups = extract_oidc_groups(&claims, &self.config.oidc_groups_claim);
                    }

                    // Fallback or enrichment from userinfo_endpoint using the access token
                    let needs_userinfo = sub.is_empty()
                        || email.is_empty()
                        || (preferred_username.is_empty() && full_name.is_empty())
                        || (groups.is_empty() && self.config.oidc_admin_group.is_some());
                    if needs_userinfo {
                        if let (Some(ui_ep), Some(at)) = (&discovery.userinfo_endpoint, access_token) {
                            if let Ok(ui_resp) = client
                                .get(ui_ep)
                                .header("Accept", "application/json")
                                .header("User-Agent", "playmat-gateway")
                                .bearer_auth(at)
                                .send()
                                .await
                            {
                                if ui_resp.status().is_success() {
                                    let ui_text = ui_resp.text().await.unwrap_or_default();
                                    if let Ok(profile) = serde_json::from_str::<Value>(&ui_text) {
                                        let ui_sub =
                                            profile.get("sub").and_then(Value::as_str).unwrap_or("").trim().to_string();
                                        if !sub.is_empty() && !ui_sub.is_empty() && ui_sub != sub {
                                            return Err(Outcome::error(
                                                INVALID_PARAMS,
                                                "OIDC userinfo subject does not match ID token",
                                            ));
                                        }
                                        if sub.is_empty() {
                                            sub = ui_sub;
                                        }
                                        if email.is_empty() {
                                            email = profile
                                                .get("email")
                                                .and_then(Value::as_str)
                                                .unwrap_or("")
                                                .trim()
                                                .to_string();
                                            email_verified =
                                                profile.get("email_verified").and_then(Value::as_bool).unwrap_or(false);
                                        }
                                        if preferred_username.is_empty() {
                                            preferred_username = profile
                                                .get("preferred_username")
                                                .and_then(Value::as_str)
                                                .unwrap_or("")
                                                .trim()
                                                .to_string();
                                        }
                                        if full_name.is_empty() {
                                            full_name = profile
                                                .get("name")
                                                .and_then(Value::as_str)
                                                .unwrap_or("")
                                                .trim()
                                                .to_string();
                                        }
                                        if groups.is_empty() {
                                            groups = extract_oidc_groups(&profile, &self.config.oidc_groups_claim);
                                        }
                                    }
                                }
                            }
                        }
                    }

                    if sub.is_empty() {
                        return Err(Outcome::error(
                            INVALID_PARAMS,
                            "OIDC response did not include a subject identifier",
                        ));
                    }
                    let display = if !preferred_username.is_empty() {
                        preferred_username
                    } else if !full_name.is_empty() {
                        full_name
                    } else if let Some((local, _)) = email.split_once('@') {
                        local.to_string()
                    } else {
                        sub.clone()
                    };

                    // Store verified identity on state in case a naming retry is needed
                    let resume = random_hex(16);
                    {
                        let mut live = self.live.lock().unwrap();
                        if let Some(st) = live.oauth_states.get_mut(state) {
                            st.verified_id = Some(sub.clone());
                            st.verified_login = Some(display.clone());
                            st.verified_email = Some(email.clone());
                            st.verified_email_verified = email_verified;
                            st.verified_groups = groups.clone();
                            st.verified_id_token = id_token.map(str::to_string);
                            st.verified_id_token_exp = exp_secs;
                            st.resume_secret = Some(resume);
                        }
                    }
                    Ok((sub, display, email, email_verified, groups, id_token.map(str::to_string), exp_secs))
                }
                .await;
                match pending_res {
                    Ok(v) => v,
                    Err(o) => {
                        self.live.lock().unwrap().oauth_states.remove(state);
                        return o;
                    }
                }
            }
        };

        let is_oidc_admin = self.oidc_matches_admin_group(&groups);
        let outcome = self
            .finish_oidc_link(
                state,
                &sub,
                &display,
                &email,
                email_verified,
                chosen_name.as_deref(),
                id_token_raw.as_deref(),
                id_token_exp,
                is_oidc_admin,
            )
            .await;
        match &outcome {
            Outcome::Result(val) if val.get("userName").is_some() => {
                self.live.lock().unwrap().oauth_states.remove(state);
            }
            Outcome::Error { .. } => {
                self.live.lock().unwrap().oauth_states.remove(state);
            }
            _ => {}
        }
        outcome
    }

    #[allow(clippy::too_many_arguments)]
    async fn finish_oidc_link(
        &self,
        state: &str,
        sub: &str,
        display: &str,
        email: &str,
        email_verified: bool,
        chosen_name: Option<&str>,
        id_token_raw: Option<&str>,
        id_token_exp: i64,
        is_oidc_admin: bool,
    ) -> Outcome {
        let now = now_ms();
        let existing: Option<String> = sqlx::query_scalar("SELECT `account` FROM `oidc_link` WHERE `sub` = ?")
            .bind(sub)
            .fetch_optional(&self.admin)
            .await
            .ok()
            .flatten();

        let existing_valid = if let Some(acc) = existing {
            let still_exists: Option<String> = sqlx::query_scalar("SELECT name FROM authorized_user WHERE name = ?")
                .bind(&acc)
                .fetch_optional(&self.accounts)
                .await
                .ok()
                .flatten();
            still_exists
        } else {
            None
        };

        let account = if let Some(acc) = existing_valid {
            if let Err(msg) = self.check_account_login_allowed(&acc, now).await {
                return Outcome::error(
                    NOT_AUTHORIZED,
                    if msg.is_empty() { "Account not available".into() } else { msg },
                );
            }
            let _ = sqlx::query(
                "INSERT OR REPLACE INTO `oidc_link` (`sub`, `displayName`, `email`, `account`, `linkedAt`, `lastToken`, `lastTokenExp`) \
                 VALUES (?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(sub)
            .bind(if display.is_empty() { sub } else { display })
            .bind(email)
            .bind(&acc)
            .bind(now)
            .bind(id_token_raw)
            .bind(id_token_exp)
            .execute(&self.admin)
            .await;
            acc
        } else {
            let candidate = chosen_name
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .unwrap_or_else(|| suggest_oidc_name(display, sub));
            let name_valid = candidate.len() >= self.config.min_user_name_length as usize
                && candidate.len() <= self.config.max_user_name_length as usize
                && candidate.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
            let taken = candidate.eq_ignore_ascii_case("Admin")
                || sqlx::query_scalar::<_, String>("SELECT name FROM authorized_user WHERE name = ?")
                    .bind(&candidate)
                    .fetch_optional(&self.accounts)
                    .await
                    .ok()
                    .flatten()
                    .is_some();
            if !name_valid || taken {
                let resume = self.live.lock().unwrap().oauth_states.get(state).and_then(|s| s.resume_secret.clone());
                let problem = if !name_valid {
                    Some(format!(
                        "Name must be {} to {} letters, numbers, _ or -",
                        self.config.min_user_name_length, self.config.max_user_name_length
                    ))
                } else if chosen_name.is_some() {
                    Some("That name is taken. Choose another.".to_string())
                } else {
                    None
                };
                return Outcome::Result(json!({
                    "suggestedName": suggest_oidc_name(display, sub),
                    "nameProblem": problem,
                    "resume": resume,
                }));
            }
            let reg_open = self.setting_value("registration").await.unwrap_or_else(|| "open".into()) == "open";
            let allowlist_mode = self.current_access_mode().await == "allowlist";
            let is_owner = !self.config.owner.is_empty() && candidate.eq_ignore_ascii_case(&self.config.owner);
            if (!reg_open || allowlist_mode)
                && !is_owner
                && !is_oidc_admin
                && !self.is_listed_name_or_email(&candidate, email).await
            {
                return Outcome::error(NOT_AUTHORIZED, "Registration is restricted; an allowlist entry is required");
            }
            let salt = random_bytes(16);
            let pw = random_hex(16);
            let digest = shiro_hash(&pw, &salt, SHIRO_ITERATIONS);
            let mail = if email.is_empty() { format!("{candidate}@oauth.local") } else { email.to_string() };
            if let Err(e) = sqlx::query(
                "INSERT INTO authorized_user (name, password, salt, hashAlgorithm, hashIterations, email, active) \
                 VALUES (?, ?, ?, 'SHA-256', ?, ?, 1)",
            )
            .bind(&candidate)
            .bind(base64_encode(&digest))
            .bind(base64_encode(&salt))
            .bind(SHIRO_ITERATIONS)
            .bind(&mail)
            .execute(&self.accounts)
            .await
            {
                warn!("finish_oidc_link insert failed for {candidate}: {e}");
                return Outcome::error(INVALID_PARAMS, "That user name or email is already registered");
            }
            let _ = sqlx::query(
                "INSERT OR REPLACE INTO `oidc_link` (`sub`, `displayName`, `email`, `account`, `linkedAt`, `lastToken`, `lastTokenExp`) \
                 VALUES (?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(sub)
            .bind(if display.is_empty() { sub } else { display })
            .bind(email)
            .bind(&candidate)
            .bind(now)
            .bind(id_token_raw)
            .bind(id_token_exp)
            .execute(&self.admin)
            .await;
            if email_verified && !email.is_empty() {
                let _ = sqlx::query("INSERT OR REPLACE INTO email_verified (name, email, verifiedAt) VALUES (?, ?, ?)")
                    .bind(&candidate)
                    .bind(email)
                    .bind(now)
                    .execute(&self.accounts)
                    .await;
            }
            candidate
        };

        let raw_token = random_hex(32);
        let hash = sha256_hex(raw_token.as_bytes());
        let _ = sqlx::query("INSERT INTO remembered_login (tokenHash, name, lastUsed) VALUES (?, ?, ?)")
            .bind(&hash)
            .bind(&account)
            .bind(now)
            .execute(&self.accounts)
            .await;

        let id_token_ref = if id_token_raw.is_some() || is_oidc_admin {
            let ref_key = random_hex(16);
            self.live.lock().unwrap().oidc_token_refs.insert(
                ref_key.clone(),
                OidcTokenEntry {
                    raw: id_token_raw.unwrap_or_default().to_string(),
                    exp: id_token_exp,
                    sub: sub.to_string(),
                    admin: is_oidc_admin,
                    expires_at: now + CODE_TTL_MS,
                },
            );
            Some(ref_key)
        } else {
            None
        };

        let mut resp = Map::new();
        resp.insert("userName".into(), json!(account));
        resp.insert("rememberToken".into(), json!(raw_token));
        if let Some(r) = id_token_ref {
            resp.insert("idTokenRef".into(), json!(r));
        }
        if is_oidc_admin {
            resp.insert("oidcAdmin".into(), json!(true));
        }
        Outcome::Result(Value::Object(resp))
    }

    async fn finish_external_link(
        &self,
        provider: &str,
        gh_id: i64,
        login: &str,
        email: &str,
        chosen_name: Option<&str>,
    ) -> Outcome {
        let now = now_ms();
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
        let existing_valid = if let Some(acc) = existing {
            sqlx::query_scalar::<_, String>("SELECT name FROM authorized_user WHERE name = ?")
                .bind(&acc)
                .fetch_optional(&self.accounts)
                .await
                .ok()
                .flatten()
        } else {
            None
        };
        let account = if let Some(acc) = existing_valid {
            if let Err(msg) = self.check_account_login_allowed(&acc, now).await {
                return Outcome::error(
                    NOT_AUTHORIZED,
                    if msg.is_empty() { "Account not available".into() } else { msg },
                );
            }
            acc
        } else if let Some(name) = chosen_name.filter(|s| !s.trim().is_empty()) {
            let name = name.trim().to_string();
            let name_valid = self.is_valid_username(&name);
            let reserved = name.eq_ignore_ascii_case("Admin");
            let taken = reserved
                || sqlx::query_scalar::<_, String>("SELECT name FROM authorized_user WHERE name = ?")
                    .bind(&name)
                    .fetch_optional(&self.accounts)
                    .await
                    .ok()
                    .flatten()
                    .is_some();
            if !name_valid || taken {
                let problem = if !name_valid {
                    format!(
                        "Name must be {} to {} letters, numbers, _ or -",
                        self.config.min_user_name_length, self.config.max_user_name_length
                    )
                } else if reserved {
                    "That name is reserved. Choose another.".to_string()
                } else {
                    "That name is taken. Choose another.".to_string()
                };
                return Outcome::Result(json!({
                    "suggestedName": login,
                    "nameProblem": problem,
                }));
            }
            let reg_open = self.setting_value("registration").await.unwrap_or_else(|| "open".into()) == "open";
            let allowlist_mode = self.current_access_mode().await == "allowlist";
            let is_owner = !self.config.owner.is_empty() && name.eq_ignore_ascii_case(&self.config.owner);
            if (!reg_open || allowlist_mode) && !is_owner && !self.is_listed_name_or_email(&name, email).await {
                return Outcome::error(NOT_AUTHORIZED, "Registration is restricted; an allowlist entry is required");
            }
            let salt = random_bytes(16);
            let pw = random_hex(16);
            let digest = shiro_hash(&pw, &salt, SHIRO_ITERATIONS);
            let mail = if email.is_empty() { format!("{name}@oauth.local") } else { email.to_string() };
            if let Err(e) = sqlx::query(
                "INSERT INTO authorized_user (name, password, salt, hashAlgorithm, hashIterations, email, active) \
                 VALUES (?, ?, ?, 'SHA-256', ?, ?, 1)",
            )
            .bind(&name)
            .bind(base64_encode(&digest))
            .bind(base64_encode(&salt))
            .bind(SHIRO_ITERATIONS)
            .bind(&mail)
            .execute(&self.accounts)
            .await
            {
                warn!("finish_external_link insert failed for {name}: {e}");
                return Outcome::error(INVALID_PARAMS, "That user name or email is already registered");
            }
            if provider == "github" {
                let _ = sqlx::query(
                    "INSERT OR REPLACE INTO `github_link` (`githubId`, `login`, `account`, `linkedAt`) VALUES (?, ?, ?, ?)",
                )
                .bind(gh_id)
                .bind(login)
                .bind(&name)
                .bind(now)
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
                .bind(now)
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
            .bind(now)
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
        let turnstile = p_opt_str(params, 3);
        if email.is_empty() || !email.contains('@') {
            return Outcome::error(INVALID_PARAMS, "A valid email address is required");
        }
        let now = now_ms();
        if !self.take_rate_slot(&format!("access_req:{}", caller.ip), now, REGISTER_PER_HOUR) {
            return Outcome::error(RATE_LIMITED, "Too many requests from this address");
        }
        if let Err(problem) = self.verify_turnstile(turnstile.as_deref(), &caller.ip).await {
            return Outcome::error(INVALID_PARAMS, problem);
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
        } else if is_admin {
            sqlx::query_scalar("SELECT COUNT(*) FROM authorized_user WHERE LOWER(name) LIKE ? OR LOWER(email) LIKE ?")
                .bind(&pattern)
                .bind(&pattern)
                .fetch_one(&self.accounts)
                .await
                .unwrap_or(0)
        } else {
            sqlx::query_scalar("SELECT COUNT(*) FROM authorized_user WHERE LOWER(name) LIKE ?")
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
        } else if is_admin {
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
        } else {
            sqlx::query(
                "SELECT name, email, active, lockedUntil, chatLockedUntil, lastConnection \
                 FROM authorized_user WHERE LOWER(name) LIKE ? \
                 ORDER BY name LIMIT 50 OFFSET ?",
            )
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
        let emailed = if !email.is_empty() {
            let body = format!(
                "The server's staff made a code to reset {name}'s password: {code}\n\
                 Enter it under Forgot password with this email address."
            );
            match self.send_email(&email, "Password reset code", &body).await {
                Ok(sent) => sent,
                Err(err) => {
                    warn!("adminResetCode SMTP delivery failed for {name}: {err}");
                    false
                }
            }
        } else {
            false
        };
        self.record_audit(
            &actor,
            "user.resetcode",
            Some(&name),
            Some(if emailed { "emailed" } else { "shown" }),
            reason.as_deref(),
        )
        .await;
        Outcome::Result(json!({
            "code": code,
            "email": email,
            "expiresAt": expires_at,
            "emailed": emailed,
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
            let canonical = canonical_setting_key(name);
            let _ = sqlx::query("DELETE FROM `admin_setting` WHERE `name` = ? OR `name` = ?")
                .bind(canonical)
                .bind(name)
                .execute(&self.admin)
                .await;
            self.record_audit(&actor, &format!("setting.{name}"), None, Some("config"), reason.as_deref()).await;
        } else {
            let canonical = canonical_setting_key(name);
            self.set_setting_raw(canonical, value, &actor).await;
            if canonical != name {
                let _ =
                    sqlx::query("DELETE FROM `admin_setting` WHERE `name` = ?").bind(name).execute(&self.admin).await;
            }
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
        let mut owned: std::collections::HashSet<(String, String)> = std::collections::HashSet::new();
        let perk_rows = sqlx::query("SELECT kind, item FROM perks WHERE account = ?")
            .bind(&name)
            .fetch_all(&self.support)
            .await
            .unwrap_or_default();
        for row in perk_rows {
            let kind: String = row.try_get(0).unwrap_or_default();
            let item: String = row.try_get(1).unwrap_or_default();
            if !kind.is_empty() && !item.is_empty() {
                owned.insert((kind, item));
            }
        }
        if let Some(career) = self.career_pool() {
            let key = name.to_lowercase();
            let unlock_rows = sqlx::query("SELECT kind, item FROM unlocks WHERE LOWER(user) = ?")
                .bind(&key)
                .fetch_all(&career)
                .await
                .unwrap_or_default();
            for row in unlock_rows {
                let kind: String = row.try_get(0).unwrap_or_default();
                let item: String = row.try_get(1).unwrap_or_default();
                if !kind.is_empty() && !item.is_empty() {
                    owned.insert((kind, item));
                }
            }
        }
        let owned_item = |kind: &str, val: Option<String>| -> Option<String> {
            val.filter(|s| owned.contains(&(kind.to_string(), s.clone())))
        };
        let sleeve = get("sleeve")
            .filter(|s| FREE_SLEEVES.contains(&s.as_str()) || owned.contains(&("sleeve".to_string(), s.clone())));
        let cloth = get("cloth")
            .filter(|s| FREE_CLOTHS.contains(&s.as_str()) || owned.contains(&("playmat".to_string(), s.clone())));
        let avatar = owned_item("avatar", get("avatar"));
        let frame = owned_item("frame", get("frame"));
        let title = owned_item("title", get("title"));
        let flair = owned_item("flair", get("flair"));
        let pet = owned_item("pet", get("pet"));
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
            } else if let Some(bot_look) = self.bot_persona_lookup.read().unwrap().as_ref().and_then(|f| f(name)) {
                out.push(bot_look);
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
        let support_on = self.setting_value("support.enabled").await.unwrap_or_else(|| "on".into()) != "off";
        let goal_cents: i64 = self
            .setting_value("support.goalCents")
            .await
            .and_then(|v| v.parse().ok())
            .unwrap_or(DEFAULT_SUPPORT_GOAL_CENTS);
        let kofi_url = self.setting_value("support.kofiUrl").await.unwrap_or_default().trim().to_string();
        let sponsors_url = self.setting_value("support.sponsorsUrl").await.unwrap_or_default().trim().to_string();
        let costs_raw = self.setting_value("support.costs").await.unwrap_or_else(|| DEFAULT_SUPPORT_COSTS.to_string());
        let costs = parse_support_costs(&costs_raw);
        let enabled = support_on && !(kofi_url.is_empty() && sponsors_url.is_empty());

        let now = now_ms();
        let (month_start, month_end, month_label) = current_utc_month_window(now);
        let month_cents: i64 = sqlx::query_scalar(
            "SELECT COALESCE(SUM(amount_cents), 0) FROM payments \
             WHERE revoked = 0 AND received_at >= ? AND received_at < ? \
               AND (currency IS NULL OR UPPER(currency) = 'USD')",
        )
        .bind(month_start)
        .bind(month_end)
        .fetch_one(&self.support)
        .await
        .unwrap_or(0);
        let supporter_rows = sqlx::query(
            "SELECT id, account, sponsor_id, email_hash FROM payments \
             WHERE revoked = 0 AND received_at >= ? AND received_at < ?",
        )
        .bind(month_start)
        .bind(month_end)
        .fetch_all(&self.support)
        .await
        .unwrap_or_default();
        let mut seen_payers = std::collections::HashSet::new();
        for r in &supporter_rows {
            let acc: Option<String> = r.try_get("account").ok().flatten();
            let sponsor: i64 = r.try_get::<Option<i64>, _>("sponsor_id").ok().flatten().unwrap_or(0);
            let email: Option<String> = r.try_get("email_hash").ok().flatten();
            let key = match (acc, email) {
                (Some(a), _) if !a.is_empty() => format!("a:{}", a.to_lowercase()),
                _ if sponsor > 0 => format!("g:{sponsor}"),
                (None, Some(e)) if !e.is_empty() => format!("e:{e}"),
                _ => format!("p:{}", r.try_get::<i64, _>("id").unwrap_or(0)),
            };
            seen_payers.insert(key);
        }
        let supporters = seen_payers.len() as i64;

        // Public supporters wall, newest first, max 24, deduplicated case-insensitively.
        let wall_pref_rows =
            sqlx::query("SELECT account, wall FROM prefs").fetch_all(&self.support).await.unwrap_or_default();
        let mut on_wall = std::collections::HashSet::new();
        for r in wall_pref_rows {
            if r.try_get::<i64, _>("wall").unwrap_or(0) != 0 {
                if let Ok(acc) = r.try_get::<String, _>("account") {
                    on_wall.insert(acc.to_lowercase());
                }
            }
        }
        let payment_wall_rows = sqlx::query(
            "SELECT account, from_name, is_public FROM payments \
             WHERE revoked = 0 AND received_at >= ? AND received_at < ? \
             ORDER BY received_at DESC, id DESC",
        )
        .bind(month_start)
        .bind(month_end)
        .fetch_all(&self.support)
        .await
        .unwrap_or_default();
        let mut seen_names = std::collections::HashSet::new();
        let mut public_supporters: Vec<String> = Vec::new();
        for r in payment_wall_rows {
            let acc: Option<String> = r.try_get("account").ok().flatten();
            let from_name: Option<String> = r.try_get("from_name").ok().flatten();
            let is_public = r.try_get::<i64, _>("is_public").unwrap_or(0) != 0;
            let display = match acc {
                Some(ref a) if !a.is_empty() => on_wall.contains(&a.to_lowercase()).then(|| a.clone()),
                _ if is_public => from_name.map(|n| n.trim().to_string()).filter(|n| !n.is_empty()),
                _ => None,
            };
            if let Some(name) = display {
                if seen_names.insert(name.to_lowercase()) {
                    public_supporters.push(name);
                    if public_supporters.len() >= 24 {
                        break;
                    }
                }
            }
        }

        let mut obj = Map::new();
        obj.insert("enabled".into(), json!(enabled));
        obj.insert("goalCents".into(), json!(goal_cents));
        obj.insert("monthCents".into(), json!(month_cents));
        obj.insert("raisedCents".into(), json!(month_cents));
        obj.insert("monthLabel".into(), json!(month_label));
        obj.insert("supporters".into(), json!(supporters));
        obj.insert("kofiUrl".into(), json!(kofi_url));
        obj.insert("sponsorsUrl".into(), json!(sponsors_url));
        obj.insert("costs".into(), json!(costs));
        obj.insert("publicSupporters".into(), json!(public_supporters));
        obj.insert("wall".into(), json!(public_supporters));
        if let Some(account) = viewer {
            let mut code: Option<String> = sqlx::query_scalar("SELECT code FROM codes WHERE account = ?")
                .bind(account)
                .fetch_optional(&self.support)
                .await
                .ok()
                .flatten();
            if code.is_none() {
                for attempt in 0..60 {
                    let len = 4 + attempt / 20;
                    let candidate = random_support_code(len);
                    let added = sqlx::query("INSERT OR IGNORE INTO codes (account, code, created_at) VALUES (?, ?, ?)")
                        .bind(account)
                        .bind(&candidate)
                        .bind(now)
                        .execute(&self.support)
                        .await;
                    if added.as_ref().is_ok_and(|r| r.rows_affected() == 1) {
                        code = Some(candidate);
                        break;
                    }
                }
            }
            let perk_rows = sqlx::query(
                "SELECT kind, item, granted_at FROM perks WHERE account = ? ORDER BY granted_at, kind, item",
            )
            .bind(account)
            .fetch_all(&self.support)
            .await
            .unwrap_or_default();
            let mut since: i64 = 0;
            let perks: Vec<Value> = perk_rows
                .iter()
                .map(|r| {
                    let granted_at = r.try_get::<i64, _>("granted_at").unwrap_or(0);
                    since = if since == 0 { granted_at } else { since.min(granted_at) };
                    json!({
                        "kind": r.try_get::<String, _>("kind").unwrap_or_default(),
                        "item": r.try_get::<String, _>("item").unwrap_or_default(),
                        "grantedAt": granted_at,
                    })
                })
                .collect();
            let my_payments = sqlx::query(
                "SELECT kind, received_at FROM payments WHERE account = ? AND revoked = 0 ORDER BY received_at, id",
            )
            .bind(account)
            .fetch_all(&self.support)
            .await
            .unwrap_or_default();
            let mut supporter = false;
            const DAY_MS: i64 = 24 * 60 * 60 * 1000;
            for r in my_payments {
                let received = r.try_get::<i64, _>("received_at").unwrap_or(0);
                let kind = r.try_get::<String, _>("kind").unwrap_or_default();
                since = if since == 0 { received } else { since.min(received) };
                let age = now - received;
                if age < 30 * DAY_MS || (kind == "membership" && age < 35 * DAY_MS) {
                    supporter = true;
                }
            }
            let wall_pref = sqlx::query_scalar::<_, i64>("SELECT wall FROM prefs WHERE account = ?")
                .bind(account)
                .fetch_optional(&self.support)
                .await
                .ok()
                .flatten()
                .unwrap_or(0)
                != 0;
            let notice = sqlx::query_scalar::<_, i64>("SELECT 1 FROM notices WHERE account = ?")
                .bind(account)
                .fetch_optional(&self.support)
                .await
                .ok()
                .flatten()
                .is_some();
            obj.insert(
                "you".into(),
                json!({
                    "code": code,
                    "supporter": supporter,
                    "since": since,
                    "perks": perks,
                    "wall": wall_pref,
                    "notice": notice,
                }),
            );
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
                "INSERT OR REPLACE INTO sponsorships (github_id, login, monthly_cents, active, account, since, updated_at) \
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
            let _ = sqlx::query("INSERT OR IGNORE INTO perks (account, kind, item, granted_at) VALUES (?, ?, ?, ?)")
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

    fn is_valid_username(&self, name: &str) -> bool {
        name.len() >= self.config.min_user_name_length as usize
            && name.len() <= self.config.max_user_name_length as usize
            && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    }

    async fn check_account_login_allowed(&self, name: &str, now: i64) -> Result<String, String> {
        let row = sqlx::query("SELECT name, active, lockedUntil FROM authorized_user WHERE name = ?")
            .bind(name)
            .fetch_optional(&self.accounts)
            .await
            .ok()
            .flatten();
        let Some(row) = row else {
            return Err(String::new());
        };
        let canonical: String = row.try_get(0).unwrap_or_default();
        let active: bool = row.try_get(1).unwrap_or(true);
        let locked_str: Option<String> = row.try_get(2).ok().flatten();
        if !active {
            return Err("Account is deactivated".into());
        }
        let locked_in_mem =
            self.live.lock().unwrap().locked_memory.get(&canonical.to_lowercase()).is_some_and(|&until| until > now);
        if locked_in_mem || locked_str.as_deref().and_then(parse_date).is_some_and(|t| t > now) {
            return Err("Account is temporarily locked".into());
        }
        Ok(canonical)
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
        let locked_in_mem =
            self.live.lock().unwrap().locked_memory.get(&canonical.to_lowercase()).is_some_and(|&until| until > now);
        if locked_in_mem || locked_str.as_deref().and_then(parse_date).is_some_and(|t| t > now) {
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

    pub async fn setting_value(&self, name: &str) -> Option<String> {
        let canonical = canonical_setting_key(name);
        let found: Option<String> = sqlx::query_scalar("SELECT `value` FROM `admin_setting` WHERE `name` = ?")
            .bind(canonical)
            .fetch_optional(&self.admin)
            .await
            .ok()
            .flatten();
        if found.is_some() || canonical == name {
            return found;
        }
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
        let default_mode = if self.config.access_mode.eq_ignore_ascii_case("allowlist") { "allowlist" } else { "open" };
        let m = self.setting_value("access.mode").await.unwrap_or_else(|| default_mode.into());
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
        let name_lc = name.trim().to_lowercase();
        let email_lc = email.trim().to_lowercase();
        if self
            .config
            .allowlist
            .iter()
            .any(|e| (!name_lc.is_empty() && e == &name_lc) || (!email_lc.is_empty() && e == &email_lc))
        {
            return true;
        }
        let count: i64 = if email_lc.is_empty() {
            sqlx::query_scalar("SELECT COUNT(*) FROM `allow_entry` WHERE LOWER(`name`) = ?")
                .bind(&name_lc)
                .fetch_one(&self.admin)
                .await
                .unwrap_or(0)
        } else {
            sqlx::query_scalar("SELECT COUNT(*) FROM `allow_entry` WHERE LOWER(`name`) = ? OR LOWER(`email`) = ?")
                .bind(&name_lc)
                .bind(&email_lc)
                .fetch_one(&self.admin)
                .await
                .unwrap_or(0)
        };
        count > 0
    }

    async fn is_allowlisted(&self, name: &str) -> bool {
        if !self.config.owner.is_empty() && name.eq_ignore_ascii_case(&self.config.owner) {
            return true;
        }
        if self.is_listed_name_or_email(name, "").await {
            return true;
        }
        let email: String = sqlx::query_scalar("SELECT email FROM authorized_user WHERE name = ?")
            .bind(name)
            .fetch_optional(&self.accounts)
            .await
            .ok()
            .flatten()
            .unwrap_or_default();
        if !email.is_empty() && self.is_email_verified(name, &email).await {
            return self.is_listed_name_or_email("", &email).await;
        }
        false
    }

    async fn check_invite(&self, code: &str, now: i64) -> Result<(), String> {
        let row = sqlx::query("SELECT `expiresAt`, `maxUses`, `uses`, `revoked` FROM `invite` WHERE `code` = ?")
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
        if revoked {
            return Err("Invite code was revoked".into());
        }
        if expires_at > 0 && expires_at < now {
            return Err("Invite code expired".into());
        }
        if uses >= max_uses {
            return Err("Invite code has no uses left".into());
        }
        Ok(())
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
        let updated = sqlx::query(
            "UPDATE `invite` SET `uses` = `uses` + 1, `usedBy` = ? \
             WHERE `code` = ? AND `revoked` = 0 AND `uses` < `maxUses`",
        )
        .bind(&next_used)
        .bind(code)
        .execute(&self.admin)
        .await
        .map(|r| r.rows_affected())
        .unwrap_or(0);
        if updated != 1 {
            return Err("Invite code has no uses left".into());
        }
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

        // Cross-database cleanup across career.db, solo.db, ladder.db, user_stats.db, and web_presence.db
        self.delete_auxiliary_db_rows(&lc).await;

        self.revoke_restore_tokens(name);
        self.evict_user(name, 4000, reason);
    }

    async fn delete_auxiliary_db_rows(&self, lc: &str) {
        // 1. career.db (use attached pool or open file in db_dir if present)
        let career_existing = self.career_pool();
        let career_temp = if career_existing.is_none() {
            if let Some(dir) = &self.db_dir {
                open_existing_sqlite(&dir.join("career.db")).await
            } else {
                None
            }
        } else {
            None
        };
        if let Some(pool) = career_existing.as_ref().or(career_temp.as_ref()) {
            const CAREER_USER_TABLES: &[&str] = &[
                "profile",
                "cards",
                "payouts",
                "stats",
                "quests",
                "achievements",
                "unlocks",
                "weekly",
                "progress_games",
                "campaign_nodes",
                "set_unlocks",
                "runs",
                "puzzle_results",
                "challenge_results",
                "daily",
                "decks",
                "career_decks",
                "token_log",
                "pulls",
                "card_styles",
                "pet_progress",
                "league",
                "league_tokens",
                "league_decks",
            ];
            for table in CAREER_USER_TABLES {
                let sql = format!("DELETE FROM `{table}` WHERE LOWER(`user`) = ?");
                let _ = sqlx::query(&sql).bind(lc).execute(pool).await;
            }
            const CAREER_PLAYER_TABLES: &[&str] =
                &["career_profile", "career_games", "career_named_decks", "career_pets", "career_runs"];
            for table in CAREER_PLAYER_TABLES {
                let sql = format!("DELETE FROM `{table}` WHERE LOWER(`player`) = ?");
                let _ = sqlx::query(&sql).bind(lc).execute(pool).await;
            }
        }
        if let Some(pool) = career_temp {
            pool.close().await;
        }

        let Some(dir) = &self.db_dir else {
            return;
        };

        // 2. solo.db
        if let Some(pool) = open_existing_sqlite(&dir.join("solo.db")).await {
            const SOLO_USER_TABLES: &[&str] = &[
                "solo_saves",
                "solo_turns",
                "solo_jobs",
                "solo_inbox",
                "solo_adaptive",
                "solo_leaderboards",
                "solo_state",
                "saved_games",
                "jobs",
                "scores",
                "game_lines",
                "inbox",
                "user_state",
                "mined_puzzles",
            ];
            for table in SOLO_USER_TABLES {
                let sql = format!("DELETE FROM `{table}` WHERE LOWER(`user`) = ?");
                let _ = sqlx::query(&sql).bind(lc).execute(&pool).await;
            }
            let _ = sqlx::query("DELETE FROM `solo_ghosts` WHERE LOWER(`owner`) = ?").bind(lc).execute(&pool).await;
            let _ =
                sqlx::query("DELETE FROM `turn_snapshots` WHERE `game_id` NOT IN (SELECT `game_id` FROM `game_lines`)")
                    .execute(&pool)
                    .await;
            pool.close().await;
        }

        // 3. ladder.db
        if let Some(pool) = open_existing_sqlite(&dir.join("ladder.db")).await {
            const LADDER_USER_TABLES: &[&str] = &[
                "ladder_standings",
                "ladder_standing",
                "ladder_games",
                "ladder_rewards",
                "ladder_picks",
                "league_formats",
                "league_decks",
            ];
            for table in LADDER_USER_TABLES {
                let sql = format!("DELETE FROM `{table}` WHERE LOWER(`user`) = ?");
                let _ = sqlx::query(&sql).bind(lc).execute(&pool).await;
            }
            let subject = format!("user:{lc}");
            let _ = sqlx::query("DELETE FROM `ladder_rating` WHERE LOWER(`subject`) = ?")
                .bind(&subject)
                .execute(&pool)
                .await;
            pool.close().await;
        }

        // 4. user_stats.db
        if let Some(pool) = open_existing_sqlite(&dir.join("user_stats.db")).await {
            let _ = sqlx::query("DELETE FROM `user_stats` WHERE LOWER(`name`) = ?").bind(lc).execute(&pool).await;
            let _ = sqlx::query("DELETE FROM `user_stats` WHERE LOWER(`userName`) = ?").bind(lc).execute(&pool).await;
            pool.close().await;
        }

        // 5. web_presence.db
        if let Some(pool) = open_existing_sqlite(&dir.join("web_presence.db")).await {
            let _ = sqlx::query("DELETE FROM `web_presence` WHERE LOWER(`name`) = ?").bind(lc).execute(&pool).await;
            pool.close().await;
        }
    }

    async fn verify_turnstile(&self, token: Option<&str>, remote_ip: &str) -> Result<(), &'static str> {
        let Some(secret) = self.config.turnstile_secret.as_deref().map(str::trim).filter(|s| !s.is_empty()) else {
            return Ok(());
        };
        let Some(token) = token.map(str::trim).filter(|s| !s.is_empty()) else {
            return Err(TURNSTILE_MISSING);
        };
        let url = self
            .config
            .turnstile_verify_url
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(TURNSTILE_VERIFY_URL);
        let mut form = format!("secret={}&response={}", url_encode(secret), url_encode(token));
        let ip = remote_ip.trim();
        if !ip.is_empty() {
            form.push_str("&remoteip=");
            form.push_str(&url_encode(ip));
        }
        let client = reqwest::Client::builder().timeout(TURNSTILE_TIMEOUT).build().map_err(|e| {
            warn!("Turnstile HTTP client could not be built, refusing: {e}");
            TURNSTILE_UNREACHABLE
        })?;
        let resp = client
            .post(url)
            .header("Content-Type", "application/x-www-form-urlencoded")
            .body(form)
            .send()
            .await
            .map_err(|e| {
                warn!("Turnstile can't be reached, refusing: {e}");
                TURNSTILE_UNREACHABLE
            })?;
        if resp.status() != reqwest::StatusCode::OK {
            warn!("Turnstile returned HTTP {}, refusing", resp.status());
            return Err(TURNSTILE_UNREACHABLE);
        }
        let body = resp.text().await.map_err(|e| {
            warn!("Turnstile response could not be read, refusing: {e}");
            TURNSTILE_UNREACHABLE
        })?;
        parse_turnstile_response(&body)
    }

    async fn send_email(&self, to: &str, subject: &str, body: &str) -> Result<bool, String> {
        let to = to.trim();
        if to.is_empty() {
            return Err("Recipient email address is empty".into());
        }
        if let Some(host) = self.config.mail_smtp_host.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            let port = self.config.mail_smtp_port.unwrap_or(if self.config.mail_smtp_starttls { 587 } else { 465 });
            let from = self
                .config
                .mail_from
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .or_else(|| self.config.mail_user.as_deref().map(str::trim).filter(|s| !s.is_empty()))
                .unwrap_or("noreply@localhost");
            let cfg = SmtpRequest {
                host,
                port,
                starttls: self.config.mail_smtp_starttls,
                user: self.config.mail_user.as_deref().map(str::trim).filter(|s| !s.is_empty()),
                password: self.config.mail_password.as_deref().unwrap_or(""),
                from,
                to,
                subject,
                body,
            };
            smtp_send(&cfg).await?;
            return Ok(true);
        }
        if let Some(api_key) = self.config.mailgun_api_key.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            let domain = self.config.mailgun_domain.as_deref().unwrap_or("");
            return self.mailgun_send(api_key, domain, to, subject, body).await;
        }
        Ok(false)
    }

    async fn mailgun_send(
        &self,
        api_key: &str,
        domain: &str,
        to: &str,
        subject: &str,
        body: &str,
    ) -> Result<bool, String> {
        let domain = domain.trim();
        if domain.is_empty() {
            return Err("XMAGE_MAILGUN_DOMAIN is not configured".into());
        }
        let url = mailgun_messages_url(self.config.mailgun_base_url.as_deref(), domain);
        let from = self
            .config
            .mail_from
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| format!("XMage <postmaster@{domain}>"));
        let form = format!(
            "from={}&to={}&subject={}&text={}",
            url_encode(&from),
            url_encode(to),
            url_encode(subject),
            url_encode(body),
        );
        let auth = format!("Basic {}", base64_encode(format!("api:{api_key}").as_bytes()));
        let client = reqwest::Client::builder()
            .timeout(MAILGUN_TIMEOUT)
            .build()
            .map_err(|e| format!("Mailgun HTTP client error: {e}"))?;
        let resp = client
            .post(&url)
            .header("Authorization", auth)
            .header("Content-Type", "application/x-www-form-urlencoded")
            .body(form)
            .send()
            .await
            .map_err(|e| format!("Mailgun can't be reached: {e}"))?;
        if resp.status().is_success() {
            Ok(true)
        } else {
            let status = resp.status();
            let detail = resp.text().await.unwrap_or_default();
            let snippet: String = detail.chars().take(200).collect();
            Err(format!("Mailgun returned HTTP {status}: {snippet}"))
        }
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
            let entry = stored.get(canonical_setting_key(name)).or_else(|| stored.get(name));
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
            let entry = stored.get(canonical_setting_key(name)).or_else(|| stored.get(name));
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
// Turnstile & Mailgun Helpers
// =============================================================================

fn parse_turnstile_response(body: &str) -> Result<(), &'static str> {
    let answer: Value = serde_json::from_str(body).map_err(|_| {
        warn!("Turnstile answered something unreadable, refusing");
        TURNSTILE_UNREACHABLE
    })?;
    if answer.get("success").and_then(Value::as_bool) == Some(true) {
        return Ok(());
    }
    info!("Turnstile refused a token: {:?}", answer.get("error-codes"));
    Err(TURNSTILE_FAILED)
}

fn mailgun_messages_url(base_url: Option<&str>, domain: &str) -> String {
    let base =
        base_url.map(str::trim).filter(|s| !s.is_empty()).unwrap_or(DEFAULT_MAILGUN_BASE_URL).trim_end_matches('/');
    format!("{base}/{}/messages", domain.trim())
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

fn truncate_utf8(s: &str, max_bytes: usize) -> &str {
    if s.len() <= max_bytes {
        return s;
    }
    let mut end = max_bytes;
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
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

pub fn base64url_encode(input: &[u8]) -> String {
    base64_encode(input).replace('+', "-").replace('/', "_").trim_end_matches('=').to_string()
}

pub fn base64url_decode(input: &str) -> Option<Vec<u8>> {
    let mut s: String = input
        .chars()
        .filter(|c| !c.is_ascii_whitespace())
        .map(|c| match c {
            '-' => '+',
            '_' => '/',
            other => other,
        })
        .collect();
    match s.len() % 4 {
        0 => {}
        2 => s.push_str("=="),
        3 => s.push('='),
        _ => return None,
    }
    base64_decode(&s)
}

fn parse_allowlist_env(raw: &str) -> Vec<String> {
    let text = if let Some(path) = raw.strip_prefix('@') {
        match std::fs::read_to_string(path.trim()) {
            Ok(contents) => contents,
            Err(e) => {
                warn!("XMAGE_ALLOWLIST file {path} could not be read: {e}");
                return Vec::new();
            }
        }
    } else {
        raw.to_string()
    };
    let sep = if raw.starts_with('@') { ['\n', '\r'] } else { [',', '\n'] };
    text.split(|c| sep.contains(&c) || (raw.starts_with('@') && c == '\r'))
        .map(|line| {
            if raw.starts_with('@') { line.split('#').next().unwrap_or("") } else { line }.trim().to_lowercase()
        })
        .filter(|s| !s.is_empty())
        .collect()
}

fn is_safe_oidc_url(raw: &str) -> bool {
    let Ok(parsed) = url::Url::parse(raw) else {
        return false;
    };
    match parsed.scheme() {
        "https" => parsed.host_str().is_some_and(|h| !h.is_empty()),
        "http" => parsed.host_str().is_some_and(|h| matches!(h, "localhost" | "127.0.0.1" | "::1" | "[::1]")),
        _ => false,
    }
}

fn resolve_oidc_endpoint(base_url: &str, endpoint: &str) -> String {
    if endpoint.starts_with('/') {
        if let Ok(base) = url::Url::parse(base_url) {
            if let Ok(joined) = base.join(endpoint) {
                return joined.to_string();
            }
        }
    }
    endpoint.to_string()
}

fn parse_jwt_parts(jwt: &str) -> Result<(Value, Value, Vec<u8>, Vec<u8>), String> {
    let mut parts = jwt.split('.');
    let (Some(hdr_b64), Some(pay_b64), Some(sig_b64), None) = (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err("OIDC ID token is not a valid JWT".into());
    };
    let hdr_bytes =
        base64url_decode(hdr_b64).ok_or_else(|| "OIDC ID token header is not valid base64url".to_string())?;
    let pay_bytes =
        base64url_decode(pay_b64).ok_or_else(|| "OIDC ID token payload is not valid base64url".to_string())?;
    let sig_bytes =
        base64url_decode(sig_b64).ok_or_else(|| "OIDC ID token signature is not valid base64url".to_string())?;
    let header: Value =
        serde_json::from_slice(&hdr_bytes).map_err(|_| "OIDC ID token header is not valid JSON".to_string())?;
    let claims: Value =
        serde_json::from_slice(&pay_bytes).map_err(|_| "OIDC ID token payload is not valid JSON".to_string())?;
    let signing_input = format!("{hdr_b64}.{pay_b64}").into_bytes();
    Ok((header, claims, signing_input, sig_bytes))
}

fn verify_jws_with_jwks(alg: &str, kid: Option<&str>, signing_input: &[u8], sig: &[u8], jwks: &Value) -> bool {
    let Some(keys) = jwks.get("keys").and_then(Value::as_array) else {
        return false;
    };
    for key in keys {
        if let Some(wanted_kid) = kid.filter(|k| !k.is_empty()) {
            if key.get("kid").and_then(Value::as_str) != Some(wanted_kid) {
                continue;
            }
        }
        if let Some(use_str) = key.get("use").and_then(Value::as_str) {
            if use_str != "sig" {
                continue;
            }
        }
        if verify_jws_with_jwk(alg, signing_input, sig, key) {
            return true;
        }
    }
    false
}

fn verify_jws_with_jwk(alg: &str, signing_input: &[u8], sig: &[u8], key: &Value) -> bool {
    use ring::signature;
    let kty = key.get("kty").and_then(Value::as_str).unwrap_or("");
    match alg {
        "RS256" | "RS384" | "RS512" | "PS256" | "PS384" | "PS512" if kty == "RSA" => {
            let (Some(n_b64), Some(e_b64)) =
                (key.get("n").and_then(Value::as_str), key.get("e").and_then(Value::as_str))
            else {
                return false;
            };
            let (Some(n), Some(e)) = (base64url_decode(n_b64), base64url_decode(e_b64)) else {
                return false;
            };
            let params: &signature::RsaParameters = match alg {
                "RS256" => &signature::RSA_PKCS1_2048_8192_SHA256,
                "RS384" => &signature::RSA_PKCS1_2048_8192_SHA384,
                "RS512" => &signature::RSA_PKCS1_2048_8192_SHA512,
                "PS256" => &signature::RSA_PSS_2048_8192_SHA256,
                "PS384" => &signature::RSA_PSS_2048_8192_SHA384,
                "PS512" => &signature::RSA_PSS_2048_8192_SHA512,
                _ => return false,
            };
            signature::RsaPublicKeyComponents { n, e }.verify(params, signing_input, sig).is_ok()
        }
        "ES256" | "ES384" if kty == "EC" => {
            let expected_crv = if alg == "ES256" { "P-256" } else { "P-384" };
            let coord_len = if alg == "ES256" { 32 } else { 48 };
            if key.get("crv").and_then(Value::as_str) != Some(expected_crv) {
                return false;
            }
            let (Some(x_b64), Some(y_b64)) =
                (key.get("x").and_then(Value::as_str), key.get("y").and_then(Value::as_str))
            else {
                return false;
            };
            let (Some(x), Some(y)) = (base64url_decode(x_b64), base64url_decode(y_b64)) else {
                return false;
            };
            if x.len() > coord_len || y.len() > coord_len {
                return false;
            }
            let mut uncompressed = vec![0u8; 1 + coord_len * 2];
            uncompressed[0] = 0x04;
            uncompressed[1 + (coord_len - x.len())..1 + coord_len].copy_from_slice(&x);
            uncompressed[1 + coord_len + (coord_len - y.len())..].copy_from_slice(&y);
            let verify_alg =
                if alg == "ES256" { &signature::ECDSA_P256_SHA256_FIXED } else { &signature::ECDSA_P384_SHA384_FIXED };
            signature::UnparsedPublicKey::new(verify_alg, uncompressed).verify(signing_input, sig).is_ok()
        }
        _ => false,
    }
}

fn extract_oidc_groups(claims: &Value, groups_claim: &str) -> Vec<String> {
    let claim = if groups_claim.trim().is_empty() { "groups" } else { groups_claim.trim() };
    match claims.get(claim) {
        Some(Value::Array(arr)) => {
            arr.iter().filter_map(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).collect()
        }
        Some(Value::String(s)) => s.split(',').map(str::trim).filter(|g| !g.is_empty()).map(str::to_string).collect(),
        _ => Vec::new(),
    }
}

fn suggest_oidc_name(display: &str, sub: &str) -> String {
    let src = if !display.trim().is_empty() { display.trim() } else { sub.trim() };
    let mut name: String =
        src.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' }).take(14).collect();
    while name.len() < 3 {
        name.push('_');
    }
    name
}

struct SmtpRequest<'a> {
    host: &'a str,
    port: u16,
    starttls: bool,
    user: Option<&'a str>,
    password: &'a str,
    from: &'a str,
    to: &'a str,
    subject: &'a str,
    body: &'a str,
}

enum SmtpStream {
    Plain(tokio::io::BufReader<tokio::net::TcpStream>),
    Tls(Box<tokio::io::BufReader<tokio_rustls::client::TlsStream<tokio::net::TcpStream>>>),
}

impl SmtpStream {
    async fn read_reply(&mut self) -> Result<(u16, String), String> {
        use tokio::io::AsyncBufReadExt;
        let mut full = String::new();
        let mut code = 0u16;
        loop {
            let mut line = String::new();
            let n = match self {
                Self::Plain(r) => r.read_line(&mut line).await,
                Self::Tls(r) => r.read_line(&mut line).await,
            }
            .map_err(|e| format!("SMTP read error: {e}"))?;
            if n == 0 {
                return Err("SMTP server closed connection unexpectedly".into());
            }
            let trimmed = line.trim_end_matches(['\r', '\n']);
            if trimmed.len() >= 3 {
                if let Ok(c) = trimmed[..3].parse::<u16>() {
                    code = c;
                }
            }
            if !full.is_empty() {
                full.push('\n');
            }
            full.push_str(trimmed);
            // Multi-line SMTP replies have '-' at byte 3; final line has ' ' or ends at 3 chars
            if trimmed.len() < 4 || trimmed.as_bytes()[3] != b'-' {
                return Ok((code, full));
            }
        }
    }

    async fn write_all(&mut self, data: &[u8]) -> Result<(), String> {
        use tokio::io::AsyncWriteExt;
        match self {
            Self::Plain(r) => {
                r.get_mut().write_all(data).await.map_err(|e| format!("SMTP write error: {e}"))?;
                r.get_mut().flush().await.map_err(|e| format!("SMTP flush error: {e}"))?;
            }
            Self::Tls(r) => {
                r.get_mut().write_all(data).await.map_err(|e| format!("SMTP TLS write error: {e}"))?;
                r.get_mut().flush().await.map_err(|e| format!("SMTP TLS flush error: {e}"))?;
            }
        }
        Ok(())
    }

    async fn command(&mut self, cmd: &str) -> Result<(u16, String), String> {
        self.write_all(format!("{cmd}\r\n").as_bytes()).await?;
        self.read_reply().await
    }
}

fn smtp_tls_connector() -> Result<tokio_rustls::TlsConnector, String> {
    let mut roots = rustls::RootCertStore::empty();
    roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let config = rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|e| format!("TLS protocol config error: {e}"))?
        .with_root_certificates(roots)
        .with_no_client_auth();
    Ok(tokio_rustls::TlsConnector::from(Arc::new(config)))
}

fn sanitize_smtp_header(s: &str) -> String {
    s.chars().filter(|&c| c != '\r' && c != '\n').collect()
}

fn dot_stuff_smtp_body(body: &str) -> String {
    let mut out = String::with_capacity(body.len() + 16);
    for line in body.replace("\r\n", "\n").split('\n') {
        if line.starts_with('.') {
            out.push('.');
        }
        out.push_str(line);
        out.push_str("\r\n");
    }
    out
}

async fn smtp_send(req: &SmtpRequest<'_>) -> Result<(), String> {
    tokio::time::timeout(Duration::from_secs(10), smtp_send_inner(req))
        .await
        .map_err(|_| "SMTP delivery timed out".to_string())?
}

async fn smtp_send_inner(req: &SmtpRequest<'_>) -> Result<(), String> {
    let from = sanitize_smtp_header(req.from);
    let to = sanitize_smtp_header(req.to);
    let subject = sanitize_smtp_header(req.subject);
    if from.is_empty() || to.is_empty() {
        return Err("SMTP from/to address cannot be empty".into());
    }

    let use_starttls = req.starttls || req.port == 587;
    let use_implicit_tls = !use_starttls && req.port == 465;

    let tcp = tokio::net::TcpStream::connect((req.host, req.port))
        .await
        .map_err(|e| format!("SMTP connect failed ({}:{}): {e}", req.host, req.port))?;

    let mut stream = if use_implicit_tls {
        let connector = smtp_tls_connector()?;
        let server_name = rustls_pki_types::ServerName::try_from(req.host.to_string())
            .map_err(|e| format!("Invalid SMTP TLS host '{}': {e}", req.host))?;
        let tls = connector.connect(server_name, tcp).await.map_err(|e| format!("SMTPS TLS handshake failed: {e}"))?;
        SmtpStream::Tls(Box::new(tokio::io::BufReader::new(tls)))
    } else {
        SmtpStream::Plain(tokio::io::BufReader::new(tcp))
    };

    let (code, reply) = stream.read_reply().await?;
    if code != 220 {
        return Err(format!("SMTP greeting rejected ({code}): {reply}"));
    }

    let (code, mut ehlo_reply) = stream.command("EHLO playmat.local").await?;
    if code != 250 {
        return Err(format!("SMTP EHLO failed ({code}): {ehlo_reply}"));
    }

    if use_starttls {
        let (code, reply) = stream.command("STARTTLS").await?;
        if code != 220 {
            return Err(format!("SMTP STARTTLS rejected ({code}): {reply}"));
        }
        let SmtpStream::Plain(buf_tcp) = stream else {
            return Err("SMTP stream already using TLS".into());
        };
        let tcp = buf_tcp.into_inner();
        let connector = smtp_tls_connector()?;
        let server_name = rustls_pki_types::ServerName::try_from(req.host.to_string())
            .map_err(|e| format!("Invalid SMTP TLS host '{}': {e}", req.host))?;
        let tls =
            connector.connect(server_name, tcp).await.map_err(|e| format!("SMTP STARTTLS handshake failed: {e}"))?;
        stream = SmtpStream::Tls(Box::new(tokio::io::BufReader::new(tls)));
        let (code, reply) = stream.command("EHLO playmat.local").await?;
        if code != 250 {
            return Err(format!("SMTP post-STARTTLS EHLO failed ({code}): {reply}"));
        }
        ehlo_reply = reply;
    }

    if let Some(user) = req.user.filter(|u| !u.is_empty()) {
        let caps_upper = ehlo_reply.to_ascii_uppercase();
        if caps_upper.contains("LOGIN") && !caps_upper.contains("PLAIN") {
            let (code, reply) = stream.command("AUTH LOGIN").await?;
            if code != 334 {
                return Err(format!("SMTP AUTH LOGIN failed ({code}): {reply}"));
            }
            let (code, reply) = stream.command(&base64_encode(user.as_bytes())).await?;
            if code != 334 {
                return Err(format!("SMTP AUTH LOGIN username rejected ({code}): {reply}"));
            }
            let (code, reply) = stream.command(&base64_encode(req.password.as_bytes())).await?;
            if code != 235 {
                return Err(format!("SMTP AUTH LOGIN password rejected ({code}): {reply}"));
            }
        } else {
            let mut cred = Vec::with_capacity(user.len() + req.password.len() + 2);
            cred.push(0);
            cred.extend_from_slice(user.as_bytes());
            cred.push(0);
            cred.extend_from_slice(req.password.as_bytes());
            let (code, reply) = stream.command(&format!("AUTH PLAIN {}", base64_encode(&cred))).await?;
            if code != 235 {
                return Err(format!("SMTP AUTH PLAIN failed ({code}): {reply}"));
            }
        }
    }

    let (code, reply) = stream.command(&format!("MAIL FROM:<{from}>")).await?;
    if code != 250 {
        return Err(format!("SMTP MAIL FROM rejected ({code}): {reply}"));
    }

    let (code, reply) = stream.command(&format!("RCPT TO:<{to}>")).await?;
    if code != 250 && code != 251 {
        return Err(format!("SMTP RCPT TO rejected ({code}): {reply}"));
    }

    let (code, reply) = stream.command("DATA").await?;
    if code != 354 {
        return Err(format!("SMTP DATA rejected ({code}): {reply}"));
    }

    let message = format!(
        "From: {from}\r\n\
         To: {to}\r\n\
         Subject: {subject}\r\n\
         MIME-Version: 1.0\r\n\
         Content-Type: text/plain; charset=UTF-8\r\n\
         \r\n\
         {}.\r\n",
        dot_stuff_smtp_body(req.body)
    );
    stream.write_all(message.as_bytes()).await?;
    let (code, reply) = stream.read_reply().await?;
    if code != 250 {
        return Err(format!("SMTP message rejected ({code}): {reply}"));
    }

    let _ = stream.command("QUIT").await;
    Ok(())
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

fn canonical_setting_key(name: &str) -> &str {
    match name {
        "support.enabled" => "runtime.support.enabled",
        "support.goalCents" => "runtime.support.goalCents",
        "support.kofiUrl" => "runtime.support.kofiUrl",
        "support.sponsorsUrl" => "runtime.support.sponsorsUrl",
        "support.costs" => "runtime.support.costs",
        "support.discordAmounts" => "runtime.support.discordAmounts",
        "discord.tables" => "runtime.discordTables",
        "discord.events" => "runtime.discordEvents",
        "discord.matches" => "runtime.discordMatches",
        "discord.staff" => "runtime.discordStaff",
        "discord.joins" => "runtime.discordJoins",
        other => other,
    }
}

fn parse_support_costs(text: &str) -> Vec<String> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    if trimmed.starts_with('[') {
        if let Ok(Value::Array(items)) = serde_json::from_str::<Value>(trimmed) {
            return items
                .into_iter()
                .filter_map(|v| v.as_str().map(|s| s.trim().to_string()))
                .filter(|s| !s.is_empty())
                .collect();
        }
    }
    trimmed.split(['·', '\r', '\n']).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).collect()
}

fn random_support_code(length: usize) -> String {
    const ALPHABET: &[u8] = b"23456789ABCDEFGHJKMNPQRSTUVWXYZ";
    let bytes = random_bytes(length);
    let mut code = String::with_capacity(3 + length);
    code.push_str("PM-");
    for b in bytes {
        code.push(ALPHABET[usize::from(b) % ALPHABET.len()] as char);
    }
    code
}

fn current_utc_month_window(now: i64) -> (i64, i64, String) {
    let secs = now / 1000;
    let days = secs.div_euclid(86400);
    let (y, m, _) = civil_from_days(days);
    let start = days_from_civil(y, m, 1) * 86_400_000;
    let (ny, nm) = if m == 12 { (y + 1, 1) } else { (y, m + 1) };
    let end = days_from_civil(ny, nm, 1) * 86_400_000;
    (start, end, format!("{y:04}-{m:02}"))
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

        // OIDC admin group / scope / groups claim and SMTP fields
        let extra_keys = [
            "XMAGE_OIDC_ADMIN_GROUP",
            "XMAGE_OIDC_SCOPE",
            "XMAGE_OIDC_GROUPS_CLAIM",
            "XMAGE_MAIL_SMTP_PORT",
            "XMAGE_MAIL_USER",
            "XMAGE_MAIL_PASSWORD",
            "XMAGE_MAIL_FROM",
            "XMAGE_MAIL_SMTP_STARTTLS",
        ];
        let extra_saved = extra_keys.iter().map(|&k| (k, std::env::var(k).ok())).collect();
        let _extra_guard = EnvGuard(extra_saved);
        std::env::set_var("XMAGE_OIDC_ADMIN_GROUP", "playmat-admins");
        std::env::set_var("XMAGE_OIDC_SCOPE", "openid profile email roles");
        std::env::set_var("XMAGE_OIDC_GROUPS_CLAIM", "roles");
        std::env::set_var("XMAGE_MAIL_SMTP_PORT", "587");
        std::env::set_var("XMAGE_MAIL_USER", "bot@example.com");
        std::env::set_var("XMAGE_MAIL_PASSWORD", "pw");
        std::env::set_var("XMAGE_MAIL_FROM", "noreply@example.com");
        std::env::set_var("XMAGE_MAIL_SMTP_STARTTLS", "true");
        let extra = ServerConfig::from_env();
        assert_eq!(extra.oidc_admin_group.as_deref(), Some("playmat-admins"));
        assert_eq!(extra.oidc_scope, "openid profile email roles");
        assert_eq!(extra.oidc_groups_claim, "roles");
        assert_eq!(extra.mail_smtp_port, Some(587));
        assert_eq!(extra.mail_user.as_deref(), Some("bot@example.com"));
        assert_eq!(extra.mail_password.as_deref(), Some("pw"));
        assert_eq!(extra.mail_from.as_deref(), Some("noreply@example.com"));
        assert!(extra.mail_smtp_starttls);
    }

    fn sign_es256_jwt(key_pair: &ring::signature::EcdsaKeyPair, kid: &str, claims: &Value) -> String {
        let header = json!({"alg": "ES256", "typ": "JWT", "kid": kid});
        let h_b64 = base64url_encode(header.to_string().as_bytes());
        let p_b64 = base64url_encode(claims.to_string().as_bytes());
        let signing_input = format!("{h_b64}.{p_b64}");
        let rng = ring::rand::SystemRandom::new();
        let sig = key_pair.sign(&rng, signing_input.as_bytes()).unwrap();
        let s_b64 = base64url_encode(sig.as_ref());
        format!("{signing_input}.{s_b64}")
    }

    async fn spawn_mock_http<F>(handler: F) -> (std::net::SocketAddr, tokio::task::JoinHandle<()>)
    where
        F: Fn(String, String, String, String) -> (u16, String) + Send + Sync + 'static,
    {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let handler = Arc::new(handler);
        let task = tokio::spawn(async move {
            loop {
                let Ok((mut stream, _)) = listener.accept().await else {
                    break;
                };
                let handler = handler.clone();
                tokio::spawn(async move {
                    let mut buf = vec![0u8; 16384];
                    let mut total = 0usize;
                    let header_end;
                    loop {
                        let Ok(n) = stream.read(&mut buf[total..]).await else {
                            return;
                        };
                        if n == 0 {
                            return;
                        }
                        total += n;
                        if let Some(pos) = buf[..total].windows(4).position(|w| w == b"\r\n\r\n") {
                            header_end = pos + 4;
                            break;
                        }
                        if total == buf.len() {
                            return;
                        }
                    }
                    let head_str = String::from_utf8_lossy(&buf[..header_end]).to_string();
                    let content_len: usize = head_str
                        .lines()
                        .find_map(|l| {
                            let (k, v) = l.split_once(':')?;
                            k.eq_ignore_ascii_case("content-length").then(|| v.trim().parse().ok()).flatten()
                        })
                        .unwrap_or(0);
                    let auth = head_str
                        .lines()
                        .find_map(|l| {
                            let (k, v) = l.split_once(':')?;
                            k.eq_ignore_ascii_case("authorization").then(|| v.trim().to_string())
                        })
                        .unwrap_or_default();
                    let mut body = buf[header_end..total].to_vec();
                    while body.len() < content_len {
                        let mut tmp = vec![0u8; (content_len - body.len()).min(4096)];
                        let Ok(n) = stream.read(&mut tmp).await else {
                            break;
                        };
                        if n == 0 {
                            break;
                        }
                        body.extend_from_slice(&tmp[..n]);
                    }
                    let first = head_str.lines().next().unwrap_or("");
                    let mut parts = first.split_whitespace();
                    let method = parts.next().unwrap_or("").to_string();
                    let path = parts.next().unwrap_or("").to_string();
                    let body_str = String::from_utf8_lossy(&body).to_string();
                    let (status, resp_body) = handler(method, path, auth, body_str);
                    let resp = format!(
                        "HTTP/1.1 {status} OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{resp_body}",
                        resp_body.len()
                    );
                    let _ = stream.write_all(resp.as_bytes()).await;
                });
            }
        });
        (addr, task)
    }

    #[tokio::test]
    async fn oidc_full_discovery_token_jwks_and_admin_group_flow() {
        use ring::signature::KeyPair;
        let rng = ring::rand::SystemRandom::new();
        let pkcs8 =
            ring::signature::EcdsaKeyPair::generate_pkcs8(&ring::signature::ECDSA_P256_SHA256_FIXED_SIGNING, &rng)
                .unwrap();
        let key_pair = Arc::new(
            ring::signature::EcdsaKeyPair::from_pkcs8(
                &ring::signature::ECDSA_P256_SHA256_FIXED_SIGNING,
                pkcs8.as_ref(),
                &rng,
            )
            .unwrap(),
        );
        let pub_bytes = key_pair.public_key().as_ref();
        assert_eq!(pub_bytes.len(), 65);
        assert_eq!(pub_bytes[0], 0x04);
        let jwk_x = base64url_encode(&pub_bytes[1..33]);
        let jwk_y = base64url_encode(&pub_bytes[33..65]);

        let expected_nonce: Arc<Mutex<String>> = Arc::new(Mutex::new(String::new()));
        let expected_nonce_srv = expected_nonce.clone();
        let kp_srv = key_pair.clone();
        let issuer_slot: Arc<Mutex<String>> = Arc::new(Mutex::new(String::new()));
        let issuer_srv = issuer_slot.clone();

        let (addr, server) = spawn_mock_http(move |method, path, _auth, body| {
            let issuer = issuer_srv.lock().unwrap().clone();
            match (method.as_str(), path.as_str()) {
                ("GET", "/.well-known/openid-configuration") => (
                    200,
                    json!({
                        "issuer": issuer,
                        "authorization_endpoint": "/oauth/authorize",
                        "token_endpoint": "/oauth/token",
                        "jwks_uri": "/oauth/jwks",
                        "userinfo_endpoint": "/oauth/userinfo",
                        "end_session_endpoint": "/oauth/logout",
                        "id_token_signing_alg_values_supported": ["ES256"]
                    })
                    .to_string(),
                ),
                ("GET", "/oauth/jwks") => (
                    200,
                    json!({
                        "keys": [{
                            "kty": "EC",
                            "crv": "P-256",
                            "use": "sig",
                            "kid": "k1",
                            "x": jwk_x,
                            "y": jwk_y
                        }]
                    })
                    .to_string(),
                ),
                ("POST", "/oauth/token") => {
                    assert!(body.contains("grant_type=authorization_code"));
                    assert!(body.contains("client_id=playmat-cid"));
                    assert!(body.contains("client_secret=playmat-secret"));
                    let nonce = expected_nonce_srv.lock().unwrap().clone();
                    let exp = (now_ms() / 1000) + 3600;
                    let claims = json!({
                        "iss": issuer,
                        "sub": "sub-alice-001",
                        "aud": "playmat-cid",
                        "exp": exp,
                        "nonce": nonce,
                        "preferred_username": "AliceOIDC",
                        "email": "alice@idp.example",
                        "email_verified": true,
                        "groups": ["players", "PlaymatAdmins"]
                    });
                    let mut jwt = sign_es256_jwt(&kp_srv, "k1", &claims);
                    if body.contains("code=tampered-code") {
                        jwt.push_str("AA");
                    }
                    (200, json!({"access_token": "at-123", "id_token": jwt}).to_string())
                }
                _ => (404, json!({"error": "not found"}).to_string()),
            }
        })
        .await;

        let issuer = format!("http://{addr}");
        *issuer_slot.lock().unwrap() = issuer.clone();

        let cfg = ServerConfig {
            accounts: true,
            oidc_issuer: Some(issuer.clone()),
            oidc_client_id: Some("playmat-cid".into()),
            oidc_client_secret: Some("playmat-secret".into()),
            oidc_admin_group: Some("playmatadmins".into()),
            public_url: "https://playmat.example".into(),
            ..ServerConfig::default()
        };
        let mgr = SessionManager::in_memory(cfg).await.unwrap();
        let caller = Caller { ip: "127.0.0.1".into(), connection: 1, ..Caller::default() };

        // 1. oidcStart fetches discovery doc and uses discovered authorization_endpoint + groups scope
        let Outcome::Result(Value::String(auth_url)) = mgr.call(&caller, &req("oidcStart", vec![])).await else {
            panic!("expected oidcStart url");
        };
        assert!(auth_url.starts_with(&format!("http://{addr}/oauth/authorize?")));
        assert!(auth_url.contains("groups"));
        let parsed = url::Url::parse(&auth_url).unwrap();
        let mut state = String::new();
        let mut nonce = String::new();
        for (k, v) in parsed.query_pairs() {
            if k == "state" {
                state = v.into_owned();
            } else if k == "nonce" {
                nonce = v.into_owned();
            }
        }
        assert!(!state.is_empty());
        assert!(!nonce.is_empty());
        *expected_nonce.lock().unwrap() = nonce.clone();

        // 2. Tampered signature is rejected and consumes the OIDC state
        let bad = mgr.call(&caller, &req("oidcFinish", vec![json!(state), json!("tampered-code")])).await;
        assert!(matches!(bad, Outcome::Error { .. }), "tampered JWT must be rejected");
        assert!(!mgr.live.lock().unwrap().oauth_states.contains_key(&state));

        // 3. Start a fresh OIDC flow; valid token exchange succeeds and flags oidcAdmin + returns idTokenRef
        let Outcome::Result(Value::String(auth_url2)) = mgr.call(&caller, &req("oidcStart", vec![])).await else {
            panic!("expected second oidcStart url");
        };
        let parsed2 = url::Url::parse(&auth_url2).unwrap();
        let mut state = String::new();
        let mut nonce = String::new();
        for (k, v) in parsed2.query_pairs() {
            if k == "state" {
                state = v.into_owned();
            } else if k == "nonce" {
                nonce = v.into_owned();
            }
        }
        assert!(!state.is_empty());
        assert!(!nonce.is_empty());
        *expected_nonce.lock().unwrap() = nonce.clone();
        let Outcome::Result(finished) =
            mgr.call(&caller, &req("oidcFinish", vec![json!(state), json!("good-code")])).await
        else {
            panic!("expected oidcFinish result");
        };
        assert_eq!(finished["userName"], "AliceOIDC");
        assert_eq!(finished["oidcAdmin"], true);
        let remember = finished["rememberToken"].as_str().unwrap().to_string();
        let id_token_ref = finished["idTokenRef"].as_str().unwrap().to_string();

        // 4. connectUser with rememberToken + idTokenRef grants owner role via oidc_admin_group
        let (tx, _rx) = mpsc::unbounded_channel();
        mgr.register_connection(1, "127.0.0.1", tx);
        let connected = mgr
            .call(
                &caller,
                &req(
                    "connectUser",
                    vec![
                        json!("AliceOIDC"),
                        json!(""),
                        json!("sid-oidc-1"),
                        json!(""),
                        json!(""),
                        json!(""),
                        json!(remember),
                        json!(id_token_ref),
                    ],
                ),
            )
            .await;
        assert_eq!(connected, Outcome::Result(json!(true)));

        let authed = Caller {
            user: Some("AliceOIDC".into()),
            account: true,
            session_id: Some("sid-oidc-1".into()),
            connection: 1,
            ip: "127.0.0.1".into(),
            ..Caller::default()
        };
        let Outcome::Result(staff) = mgr.call(&authed, &req("staffMe", vec![])).await else {
            panic!("expected staffMe");
        };
        assert_eq!(staff["role"], "owner");

        // 5. oidcLogout uses discovered end_session_endpoint
        let Outcome::Result(logout) = mgr.call(&authed, &req("oidcLogout", vec![])).await else {
            panic!("expected oidcLogout");
        };
        assert!(logout["url"].as_str().unwrap().starts_with(&format!("http://{addr}/oauth/logout?")));
        assert!(logout["url"].as_str().unwrap().contains("id_token_hint="));

        server.abort();
    }

    #[tokio::test]
    async fn oidc_userinfo_fallback_and_local_verified_id() {
        let issuer_slot: Arc<Mutex<String>> = Arc::new(Mutex::new(String::new()));
        let issuer_srv = issuer_slot.clone();
        let (addr, server) = spawn_mock_http(move |method, path, auth, _body| {
            let issuer = issuer_srv.lock().unwrap().clone();
            match (method.as_str(), path.as_str()) {
                ("GET", "/.well-known/openid-configuration") => (
                    200,
                    json!({
                        "issuer": issuer,
                        "authorization_endpoint": "/authorize",
                        "token_endpoint": "/token",
                        "userinfo_endpoint": "/userinfo"
                    })
                    .to_string(),
                ),
                ("POST", "/token") => (200, json!({"access_token": "ui-access-token"}).to_string()),
                ("GET", "/userinfo") if auth == "Bearer ui-access-token" => (
                    200,
                    json!({
                        "sub": "ui-sub-42",
                        "preferred_username": "UserInfoBob",
                        "email": "bob@userinfo.example",
                        "email_verified": true
                    })
                    .to_string(),
                ),
                _ => (401, json!({"error": "unauthorized"}).to_string()),
            }
        })
        .await;

        let issuer = format!("http://{addr}");
        *issuer_slot.lock().unwrap() = issuer.clone();

        let cfg = ServerConfig {
            accounts: true,
            oidc_issuer: Some(issuer),
            oidc_client_id: Some("cid-ui".into()),
            oidc_client_secret: Some("sec-ui".into()),
            ..ServerConfig::default()
        };
        let mgr = SessionManager::in_memory(cfg).await.unwrap();
        let caller = Caller { ip: "127.0.0.1".into(), connection: 1, ..Caller::default() };

        // 1. userinfo_endpoint fallback when token endpoint returns only access_token
        let Outcome::Result(Value::String(auth_url)) = mgr.call(&caller, &req("oidcStart", vec![])).await else {
            panic!("expected oidcStart url");
        };
        let state = url::Url::parse(&auth_url)
            .unwrap()
            .query_pairs()
            .find_map(|(k, v)| (k == "state").then(|| v.into_owned()))
            .unwrap();
        let Outcome::Result(res) = mgr.call(&caller, &req("oidcFinish", vec![json!(state), json!("code-ui")])).await
        else {
            panic!("expected userinfo fallback result");
        };
        assert_eq!(res["userName"], "UserInfoBob");

        // 2. Existing local/test verified_id behavior continues working without hitting network
        mgr.live.lock().unwrap().oauth_states.insert(
            "local-state".into(),
            OAuthState {
                provider: "oidc".into(),
                created_at: now_ms(),
                nonce: None,
                resume_secret: None,
                verified_id: Some("local-sub-99".into()),
                verified_login: Some("LocalCarol".into()),
                verified_email: Some("carol@local.test".into()),
                verified_email_verified: true,
                verified_groups: Vec::new(),
                verified_id_token: None,
                verified_id_token_exp: 0,
            },
        );
        let Outcome::Result(local_res) =
            mgr.call(&caller, &req("oidcFinish", vec![json!("local-state"), json!("ignored")])).await
        else {
            panic!("expected local verified_id result");
        };
        assert_eq!(local_res["userName"], "LocalCarol");
        assert!(local_res["rememberToken"].as_str().is_some_and(|s| !s.is_empty()));

        server.abort();
    }

    #[tokio::test]
    async fn smtp_delivery_and_unconfigured_fallback() {
        use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

        #[derive(Debug, Default)]
        struct ReceivedMail {
            auth: String,
            mail_from: String,
            rcpt_to: String,
            data: String,
        }

        let received: Arc<Mutex<Vec<ReceivedMail>>> = Arc::new(Mutex::new(Vec::new()));
        let received_srv = received.clone();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let smtp_port = listener.local_addr().unwrap().port();
        let smtp_task = tokio::spawn(async move {
            loop {
                let Ok((stream, _)) = listener.accept().await else {
                    break;
                };
                let received_srv = received_srv.clone();
                tokio::spawn(async move {
                    let mut reader = BufReader::new(stream);
                    let _ = reader.get_mut().write_all(b"220 mock.smtp ESMTP\r\n").await;
                    let mut mail = ReceivedMail::default();
                    let mut line = String::new();
                    loop {
                        line.clear();
                        let Ok(n) = reader.read_line(&mut line).await else {
                            break;
                        };
                        if n == 0 {
                            break;
                        }
                        let cmd = line.trim_end_matches(['\r', '\n']);
                        let upper = cmd.to_ascii_uppercase();
                        if upper.starts_with("EHLO") || upper.starts_with("HELO") {
                            let _ = reader.get_mut().write_all(b"250-mock.smtp\r\n250 AUTH PLAIN\r\n").await;
                        } else if upper.starts_with("AUTH PLAIN ") {
                            mail.auth = cmd["AUTH PLAIN ".len()..].to_string();
                            let _ = reader.get_mut().write_all(b"235 Authentication successful\r\n").await;
                        } else if upper.starts_with("MAIL FROM:") {
                            mail.mail_from = cmd["MAIL FROM:".len()..].trim().to_string();
                            let _ = reader.get_mut().write_all(b"250 OK\r\n").await;
                        } else if upper.starts_with("RCPT TO:") {
                            mail.rcpt_to = cmd["RCPT TO:".len()..].trim().to_string();
                            let _ = reader.get_mut().write_all(b"250 OK\r\n").await;
                        } else if upper == "DATA" {
                            let _ = reader.get_mut().write_all(b"354 End data with <CR><LF>.<CR><LF>\r\n").await;
                            let mut body = String::new();
                            loop {
                                line.clear();
                                let Ok(n) = reader.read_line(&mut line).await else {
                                    break;
                                };
                                if n == 0 || line == ".\r\n" || line == ".\n" {
                                    break;
                                }
                                body.push_str(&line);
                            }
                            mail.data = body;
                            received_srv.lock().unwrap().push(std::mem::take(&mut mail));
                            let _ = reader.get_mut().write_all(b"250 Queued\r\n").await;
                        } else if upper == "QUIT" {
                            let _ = reader.get_mut().write_all(b"221 Bye\r\n").await;
                            break;
                        } else {
                            let _ = reader.get_mut().write_all(b"500 Unknown\r\n").await;
                        }
                    }
                });
            }
        });

        let cfg = ServerConfig {
            accounts: true,
            owner: "Boss".into(),
            server_name: "TestPlaymat".into(),
            mail_configured: true,
            mail_smtp_host: Some("127.0.0.1".into()),
            mail_smtp_port: Some(smtp_port),
            mail_user: Some("mailer".into()),
            mail_password: Some("secretpw".into()),
            mail_from: Some("noreply@playmat.test".into()),
            mail_smtp_starttls: false,
            ..ServerConfig::default()
        };
        let mgr = SessionManager::in_memory(cfg).await.unwrap();
        let c1 = Caller { ip: "127.0.0.1".into(), connection: 1, ..Caller::default() };
        assert_eq!(
            mgr.call(
                &c1,
                &req(
                    "authRegister",
                    vec![json!("s1"), json!("Alice"), json!("password123"), json!("alice@example.com")]
                )
            )
            .await,
            Outcome::Result(json!(true))
        );

        // 1. authSendTokenToEmail delivers reset code over SMTP
        assert_eq!(
            mgr.call(&c1, &req("authSendTokenToEmail", vec![json!("s1"), json!("alice@example.com")])).await,
            Outcome::Result(json!(true))
        );
        // 2. accountEmailVerifyStart delivers verification code over SMTP
        let alice = Caller {
            user: Some("Alice".into()),
            account: true,
            connection: 1,
            ip: "127.0.0.1".into(),
            ..Caller::default()
        };
        assert_eq!(mgr.call(&alice, &req("accountEmailVerifyStart", vec![])).await, Outcome::Result(json!(true)));
        // 3. adminResetCode delivers reset code and returns emailed: true
        let boss = Caller {
            user: Some("Boss".into()),
            account: true,
            connection: 2,
            ip: "127.0.0.1".into(),
            ..Caller::default()
        };
        let Outcome::Result(reset_resp) =
            mgr.call(&boss, &req("adminResetCode", vec![json!("Alice"), json!("forgot")])).await
        else {
            panic!("expected adminResetCode result");
        };
        assert_eq!(reset_resp["emailed"], true);
        let staff_code = reset_resp["code"].as_str().unwrap().to_string();

        {
            let mails = received.lock().unwrap();
            assert_eq!(mails.len(), 3, "expected 3 emails sent via SMTP");
            let expected_auth = base64_encode(b"\0mailer\0secretpw");
            for m in mails.iter() {
                assert_eq!(m.auth, expected_auth);
                assert_eq!(m.mail_from, "<noreply@playmat.test>");
                assert_eq!(m.rcpt_to, "<alice@example.com>");
            }
            assert!(mails[0].data.contains("Subject: Password reset code for TestPlaymat"));
            assert!(mails[1].data.contains("Subject: Confirm your email on TestPlaymat"));
            assert!(mails[2].data.contains("Subject: Password reset code"));
            assert!(mails[2].data.contains(&staff_code));
        }

        // Unconfigured SMTP graceful fallback
        let fallback_mgr =
            SessionManager::in_memory(ServerConfig { accounts: true, owner: "Boss".into(), ..ServerConfig::default() })
                .await
                .unwrap();
        assert_eq!(
            fallback_mgr
                .call(
                    &c1,
                    &req(
                        "authRegister",
                        vec![json!("s1"), json!("Alice"), json!("password123"), json!("alice@example.com")]
                    )
                )
                .await,
            Outcome::Result(json!(true))
        );
        assert_eq!(
            fallback_mgr.call(&c1, &req("authSendTokenToEmail", vec![json!("s1"), json!("alice@example.com")])).await,
            Outcome::Result(json!(true))
        );
        assert_eq!(
            fallback_mgr.call(&alice, &req("accountEmailVerifyStart", vec![])).await,
            Outcome::Result(json!(true))
        );
        let Outcome::Result(fb_reset) =
            fallback_mgr.call(&boss, &req("adminResetCode", vec![json!("Alice"), json!("no smtp")])).await
        else {
            panic!("expected fallback adminResetCode");
        };
        assert_eq!(fb_reset["emailed"], false);
        assert_eq!(fb_reset["code"].as_str().unwrap().len(), 6);

        smtp_task.abort();
    }

    #[tokio::test]
    async fn delete_account_cleans_all_auxiliary_dbs_and_skips_missing() {
        let dir = std::env::temp_dir().join(format!("playmat-del-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();

        // Populate career.db, solo.db, ladder.db, user_stats.db with rows for Alice and Bob
        let career = open_sqlite(
            &dir.join("career.db"),
            &[
                "CREATE TABLE profile (user TEXT PRIMARY KEY, coins INTEGER)",
                "CREATE TABLE cards (user TEXT, name TEXT)",
                "CREATE TABLE career_named_decks (id TEXT PRIMARY KEY, player TEXT)",
            ],
        )
        .await
        .unwrap();
        for (u, c) in [("alice", 500), ("bob", 900)] {
            sqlx::query("INSERT INTO profile (user, coins) VALUES (?, ?)")
                .bind(u)
                .bind(c)
                .execute(&career)
                .await
                .unwrap();
            sqlx::query("INSERT INTO cards (user, name) VALUES (?, 'Bolt')").bind(u).execute(&career).await.unwrap();
            sqlx::query("INSERT INTO career_named_decks (id, player) VALUES (?, ?)")
                .bind(format!("d-{u}"))
                .bind(u)
                .execute(&career)
                .await
                .unwrap();
        }
        career.close().await;

        let solo = open_sqlite(
            &dir.join("solo.db"),
            &[
                "CREATE TABLE solo_saves (id TEXT PRIMARY KEY, user TEXT)",
                "CREATE TABLE solo_ghosts (code TEXT PRIMARY KEY, owner TEXT)",
                "CREATE TABLE user_state (user TEXT, key TEXT, value TEXT)",
            ],
        )
        .await
        .unwrap();
        for u in ["Alice", "Bob"] {
            sqlx::query("INSERT INTO solo_saves (id, user) VALUES (?, ?)")
                .bind(format!("s-{u}"))
                .bind(u)
                .execute(&solo)
                .await
                .unwrap();
            sqlx::query("INSERT INTO solo_ghosts (code, owner) VALUES (?, ?)")
                .bind(format!("g-{u}"))
                .bind(u)
                .execute(&solo)
                .await
                .unwrap();
            sqlx::query("INSERT INTO user_state (user, key, value) VALUES (?, 'layout', '{}')")
                .bind(u)
                .execute(&solo)
                .await
                .unwrap();
        }
        solo.close().await;

        let ladder = open_sqlite(
            &dir.join("ladder.db"),
            &[
                "CREATE TABLE ladder_standings (user TEXT, queue TEXT)",
                "CREATE TABLE ladder_rating (subject TEXT, rating REAL)",
            ],
        )
        .await
        .unwrap();
        for (u, sub) in [("Alice", "user:alice"), ("Bob", "user:bob")] {
            sqlx::query("INSERT INTO ladder_standings (user, queue) VALUES (?, 'standard')")
                .bind(u)
                .execute(&ladder)
                .await
                .unwrap();
            sqlx::query("INSERT INTO ladder_rating (subject, rating) VALUES (?, 1600.0)")
                .bind(sub)
                .execute(&ladder)
                .await
                .unwrap();
        }
        ladder.close().await;

        let stats = open_sqlite(
            &dir.join("user_stats.db"),
            &["CREATE TABLE user_stats (name TEXT PRIMARY KEY, matches INTEGER)"],
        )
        .await
        .unwrap();
        for u in ["Alice", "Bob"] {
            sqlx::query("INSERT INTO user_stats (name, matches) VALUES (?, 10)").bind(u).execute(&stats).await.unwrap();
        }
        stats.close().await;

        let cfg = ServerConfig { accounts: true, owner: "Boss".into(), ..ServerConfig::default() };
        let mgr = SessionManager::open_dir(&dir, cfg.clone()).await.unwrap();
        let c1 = Caller { ip: "127.0.0.1".into(), connection: 1, ..Caller::default() };
        for (u, mail) in [("Alice", "alice@example.com"), ("Bob", "bob@example.com")] {
            assert_eq!(
                mgr.call(&c1, &req("authRegister", vec![json!("s1"), json!(u), json!("password123"), json!(mail)]))
                    .await,
                Outcome::Result(json!(true))
            );
        }

        let boss = Caller {
            user: Some("Boss".into()),
            account: true,
            connection: 2,
            ip: "127.0.0.1".into(),
            ..Caller::default()
        };
        assert_eq!(
            mgr.call(&boss, &req("adminDeleteAccount", vec![json!("Alice"), json!("user requested deletion")])).await,
            Outcome::Result(json!(true))
        );

        // Verify Alice is gone from every auxiliary DB while Bob remains intact
        let check_count = |file: &str, sql: &str| {
            let p = dir.join(file);
            let sql = sql.to_string();
            async move {
                let pool = open_existing_sqlite(&p).await.unwrap();
                let n: i64 = sqlx::query_scalar(&sql).fetch_one(&pool).await.unwrap();
                pool.close().await;
                n
            }
        };
        assert_eq!(check_count("career.db", "SELECT COUNT(*) FROM profile WHERE LOWER(user) = 'alice'").await, 0);
        assert_eq!(check_count("career.db", "SELECT COUNT(*) FROM cards WHERE LOWER(user) = 'alice'").await, 0);
        assert_eq!(
            check_count("career.db", "SELECT COUNT(*) FROM career_named_decks WHERE LOWER(player) = 'alice'").await,
            0
        );
        assert_eq!(check_count("career.db", "SELECT COUNT(*) FROM profile WHERE LOWER(user) = 'bob'").await, 1);

        assert_eq!(check_count("solo.db", "SELECT COUNT(*) FROM solo_saves WHERE LOWER(user) = 'alice'").await, 0);
        assert_eq!(check_count("solo.db", "SELECT COUNT(*) FROM solo_ghosts WHERE LOWER(owner) = 'alice'").await, 0);
        assert_eq!(check_count("solo.db", "SELECT COUNT(*) FROM user_state WHERE LOWER(user) = 'alice'").await, 0);
        assert_eq!(check_count("solo.db", "SELECT COUNT(*) FROM solo_saves WHERE LOWER(user) = 'bob'").await, 1);

        assert_eq!(
            check_count("ladder.db", "SELECT COUNT(*) FROM ladder_standings WHERE LOWER(user) = 'alice'").await,
            0
        );
        assert_eq!(
            check_count("ladder.db", "SELECT COUNT(*) FROM ladder_rating WHERE subject = 'user:alice'").await,
            0
        );
        assert_eq!(
            check_count("ladder.db", "SELECT COUNT(*) FROM ladder_standings WHERE LOWER(user) = 'bob'").await,
            1
        );

        assert_eq!(
            check_count("user_stats.db", "SELECT COUNT(*) FROM user_stats WHERE LOWER(name) = 'alice'").await,
            0
        );
        assert_eq!(check_count("user_stats.db", "SELECT COUNT(*) FROM user_stats WHERE LOWER(name) = 'bob'").await, 1);

        // Also test graceful skip when auxiliary DB files do not exist yet
        let empty_dir = std::env::temp_dir().join(format!("playmat-del-empty-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&empty_dir).unwrap();
        let mgr2 = SessionManager::open_dir(&empty_dir, cfg).await.unwrap();
        assert_eq!(
            mgr2.call(
                &c1,
                &req("authRegister", vec![json!("s1"), json!("Eve"), json!("password123"), json!("eve@example.com")])
            )
            .await,
            Outcome::Result(json!(true))
        );
        assert_eq!(
            mgr2.call(&boss, &req("adminDeleteAccount", vec![json!("Eve"), json!("cleanup")])).await,
            Outcome::Result(json!(true))
        );
        assert!(!empty_dir.join("career.db").exists());
        assert!(!empty_dir.join("solo.db").exists());
        assert!(!empty_dir.join("ladder.db").exists());
        assert!(!empty_dir.join("user_stats.db").exists());

        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&empty_dir);
    }

    async fn spawn_static_mock_http(
        status: u16,
        body: &'static str,
    ) -> (String, tokio::sync::oneshot::Receiver<String>) {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let (tx, rx) = tokio::sync::oneshot::channel();
        tokio::spawn(async move {
            if let Ok((mut sock, _)) = listener.accept().await {
                let mut raw = Vec::new();
                let mut buf = [0u8; 4096];
                loop {
                    let n = match tokio::time::timeout(Duration::from_secs(2), sock.read(&mut buf)).await {
                        Ok(Ok(n)) if n > 0 => n,
                        _ => break,
                    };
                    raw.extend_from_slice(&buf[..n]);
                    if let Some(pos) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
                        let headers = String::from_utf8_lossy(&raw[..pos]);
                        let content_len: usize = headers
                            .lines()
                            .find_map(|line| {
                                let (k, v) = line.split_once(':')?;
                                k.trim().eq_ignore_ascii_case("content-length").then(|| v.trim().parse().ok())?
                            })
                            .unwrap_or(0);
                        if raw.len() >= pos + 4 + content_len {
                            break;
                        }
                    }
                }
                let _ = tx.send(String::from_utf8_lossy(&raw).to_string());
                let resp = format!(
                    "HTTP/1.1 {status} OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = sock.write_all(resp.as_bytes()).await;
                let _ = sock.shutdown().await;
            }
        });
        (format!("http://{addr}"), rx)
    }

    #[tokio::test]
    async fn turnstile_verification_enforced_on_register_and_access_request() {
        let (ok_url, ok_rx) = spawn_static_mock_http(200, r#"{"success":true}"#).await;
        let cfg = ServerConfig {
            accounts: true,
            turnstile_site_key: Some("site-key-1".into()),
            turnstile_secret: Some("secret-key-1".into()),
            turnstile_verify_url: Some(ok_url),
            ..ServerConfig::default()
        };
        let mgr = SessionManager::in_memory(cfg).await.unwrap();
        let caller = Caller { ip: "203.0.113.5".into(), connection: 1, ..Caller::default() };

        // serverInfo exposes turnstileSiteKey when both site key and secret are set
        let Outcome::Result(info) = mgr.call(&caller, &req("serverInfo", vec![])).await else {
            panic!("expected serverInfo");
        };
        assert_eq!(info["turnstileSiteKey"], json!("site-key-1"));

        // Missing token is rejected before hitting the remote endpoint
        assert_eq!(
            mgr.call(
                &caller,
                &req("authRegister", vec![json!("s1"), json!("Alice"), json!("password123"), json!("a@example.com")])
            )
            .await,
            Outcome::error(INVALID_PARAMS, TURNSTILE_MISSING)
        );
        assert_eq!(
            mgr.call(&caller, &req("accessRequest", vec![json!("Alice"), json!("a@example.com"), json!("hi")])).await,
            Outcome::error(INVALID_PARAMS, TURNSTILE_MISSING)
        );

        // Valid token passes and sends secret, response, and remoteip
        assert_eq!(
            mgr.call(
                &caller,
                &req(
                    "authRegister",
                    vec![
                        json!("s1"),
                        json!("Alice"),
                        json!("password123"),
                        json!("a@example.com"),
                        Value::Null,
                        json!("tok-valid"),
                    ]
                )
            )
            .await,
            Outcome::Result(json!(true))
        );
        let raw_req = ok_rx.await.unwrap();
        assert!(raw_req.contains("secret=secret-key-1"));
        assert!(raw_req.contains("response=tok-valid"));
        assert!(raw_req.contains("remoteip=203.0.113.5"));

        // Failed Turnstile response refuses accessRequest
        let (fail_url, _fail_rx) =
            spawn_static_mock_http(200, r#"{"success":false,"error-codes":["invalid-input-response"]}"#).await;
        let mgr_fail = SessionManager::in_memory(ServerConfig {
            accounts: true,
            turnstile_site_key: Some("site-key-1".into()),
            turnstile_secret: Some("secret-key-1".into()),
            turnstile_verify_url: Some(fail_url),
            ..ServerConfig::default()
        })
        .await
        .unwrap();
        assert_eq!(
            mgr_fail
                .call(
                    &caller,
                    &req("accessRequest", vec![json!("Bob"), json!("b@example.com"), json!("note"), json!("bad-tok")])
                )
                .await,
            Outcome::error(INVALID_PARAMS, TURNSTILE_FAILED)
        );

        // Site key without secret does not advertise turnstileSiteKey
        let mgr_half = SessionManager::in_memory(ServerConfig {
            turnstile_site_key: Some("site-only".into()),
            ..ServerConfig::default()
        })
        .await
        .unwrap();
        let Outcome::Result(info_half) = mgr_half.call(&caller, &req("serverInfo", vec![])).await else {
            panic!("expected serverInfo");
        };
        assert!(info_half.get("turnstileSiteKey").is_none());
    }

    #[tokio::test]
    async fn mailgun_http_rest_delivery_sends_basic_auth_and_form() {
        assert_eq!(mailgun_messages_url(None, "mg.example.com"), "https://api.mailgun.net/v3/mg.example.com/messages");
        assert_eq!(
            mailgun_messages_url(Some("https://api.eu.mailgun.net/v3/"), "mg.example.com"),
            "https://api.eu.mailgun.net/v3/mg.example.com/messages"
        );

        let (base_url, rx) = spawn_static_mock_http(200, r#"{"id":"<msg@mg.example.com>","message":"Queued"}"#).await;
        let mgr = SessionManager::in_memory(ServerConfig {
            mail_configured: true,
            mailgun_api_key: Some("key-secret-123".into()),
            mailgun_domain: Some("mg.example.com".into()),
            mailgun_base_url: Some(base_url),
            mail_from: Some("Playmat <noreply@mg.example.com>".into()),
            ..ServerConfig::default()
        })
        .await
        .unwrap();
        let sent = mgr.send_email("player@example.com", "Verify account", "Code: 123456").await.unwrap();
        assert!(sent);
        let raw_req = rx.await.unwrap();
        assert!(raw_req.starts_with("POST /mg.example.com/messages "));
        let expected_auth = format!("Basic {}", base64_encode(b"api:key-secret-123"));
        assert!(raw_req.contains(&expected_auth));
        assert!(raw_req.contains("to=player%40example.com"));
        assert!(raw_req.contains("subject=Verify%20account"));
        assert!(raw_req.contains("text=Code%3A%20123456"));

        // Non-2xx status surfaces an error
        let (err_base, _err_rx) = spawn_static_mock_http(401, "Forbidden").await;
        let mgr_err = SessionManager::in_memory(ServerConfig {
            mail_configured: true,
            mailgun_api_key: Some("bad-key".into()),
            mailgun_domain: Some("mg.example.com".into()),
            mailgun_base_url: Some(err_base),
            ..ServerConfig::default()
        })
        .await
        .unwrap();
        let err = mgr_err.send_email("player@example.com", "Test", "Hi").await.unwrap_err();
        assert!(err.contains("401"));
    }

    #[tokio::test]
    async fn connect_user_falls_back_past_stale_restore_and_remember_tokens() {
        let mgr = SessionManager::in_memory(ServerConfig { accounts: true, ..ServerConfig::default() }).await.unwrap();
        let (tx, _rx) = mpsc::unbounded_channel();
        mgr.register_connection(1, "127.0.0.1", tx.clone());
        mgr.register_connection(2, "127.0.0.1", tx.clone());
        mgr.register_connection(3, "127.0.0.1", tx);

        let salt = random_bytes(16);
        let pw_hash = shiro_hash("validpass123", &salt, SHIRO_ITERATIONS);
        sqlx::query(
            "INSERT INTO authorized_user (name, password, salt, hashAlgorithm, hashIterations, email, active) \
             VALUES ('Alice', ?, ?, 'SHA-256', ?, 'alice@example.com', 1)",
        )
        .bind(base64_encode(&pw_hash))
        .bind(base64_encode(&salt))
        .bind(SHIRO_ITERATIONS)
        .execute(&mgr.accounts)
        .await
        .unwrap();

        let c1 = Caller { connection: 1, ip: "127.0.0.1".into(), ..Caller::default() };
        let c2 = Caller { connection: 2, ip: "127.0.0.1".into(), ..Caller::default() };
        let c3 = Caller { connection: 3, ip: "127.0.0.1".into(), ..Caller::default() };

        // Stale restore token + empty password returns false without throttling the user or IP.
        let stale_empty = mgr
            .call(&c1, &req("connectUser", vec![json!("Alice"), json!(""), json!("s1"), json!("dead-restore")]))
            .await;
        assert_eq!(stale_empty, Outcome::Result(Value::Bool(false)));
        assert!(mgr.check_throttle("ip:127.0.0.1", "name:alice", now_ms()).is_none());

        // Stale restore token + valid password succeeds.
        let stale_restore = mgr
            .call(
                &c2,
                &req("connectUser", vec![json!("Alice"), json!("validpass123"), json!("s2"), json!("dead-restore")]),
            )
            .await;
        assert_eq!(stale_restore, Outcome::Result(Value::Bool(true)));

        // Stale remember token + valid password succeeds.
        let stale_remember = mgr
            .call(
                &c3,
                &req(
                    "connectUser",
                    vec![
                        json!("Alice"),
                        json!("validpass123"),
                        json!("s3"),
                        json!(""),
                        Value::Null,
                        Value::Null,
                        json!("dead-remember"),
                    ],
                ),
            )
            .await;
        assert_eq!(stale_remember, Outcome::Result(Value::Bool(true)));
    }

    #[tokio::test]
    async fn support_status_reads_runtime_prefixed_settings_and_matches_web_shape() {
        let mgr = SessionManager::in_memory(ServerConfig::default()).await.unwrap();
        sqlx::query("INSERT INTO admin_setting (name, value, changedBy, changedAt) VALUES (?, ?, 'neri', 1)")
            .bind("runtime.support.kofiUrl")
            .bind("https://ko-fi.com/nerijs")
            .execute(&mgr.admin)
            .await
            .unwrap();
        sqlx::query("INSERT INTO admin_setting (name, value, changedBy, changedAt) VALUES (?, ?, 'neri', 1)")
            .bind("runtime.support.sponsorsUrl")
            .bind("https://github.com/sponsors/arcanite24/")
            .execute(&mgr.admin)
            .await
            .unwrap();
        sqlx::query("INSERT INTO admin_setting (name, value, changedBy, changedAt) VALUES (?, ?, 'neri', 1)")
            .bind("runtime.support.costs")
            .bind("Server cost · Domain")
            .execute(&mgr.admin)
            .await
            .unwrap();
        let now = now_ms();
        sqlx::query(
            "INSERT INTO payments (provider, provider_id, kind, amount_cents, currency, from_name, is_public, \
             received_at, revoked, sponsor_id) VALUES ('kofi', 'tx-1', 'donation', 500, 'USD', 'SupporterOne', 1, ?, 0, 0)",
        )
        .bind(now)
        .execute(&mgr.support)
        .await
        .unwrap();
        let status = mgr.public_support_json().await;
        assert_eq!(status["enabled"], json!(true));
        assert_eq!(status["kofiUrl"], json!("https://ko-fi.com/nerijs"));
        assert_eq!(status["sponsorsUrl"], json!("https://github.com/sponsors/arcanite24/"));
        assert_eq!(status["monthCents"], json!(500));
        assert_eq!(status["raisedCents"], json!(500));
        assert_eq!(status["supporters"], json!(1));
        assert_eq!(status["costs"], json!(["Server cost", "Domain"]));
        assert_eq!(status["publicSupporters"], json!(["SupporterOne"]));
        assert!(status["monthLabel"].as_str().is_some_and(|s| s.len() == 7 && s.contains('-')));
        // Also verify viewer `you` payload generates a PM- code.
        let mine = mgr.build_support_status(Some("Alice")).await;
        assert!(mine["you"]["code"].as_str().is_some_and(|c| c.starts_with("PM-")));
        assert_eq!(mine["you"]["supporter"], json!(false));
        assert_eq!(mine["you"]["wall"], json!(false));
        assert_eq!(mine["you"]["notice"], json!(false));
    }

    #[tokio::test]
    async fn github_finish_validates_name_policy_and_consumes_state() {
        let cfg = ServerConfig {
            accounts: true,
            owner: "Owner".into(),
            github_client_id: Some("gh-id".into()),
            github_client_secret: Some("gh-secret".into()),
            ..ServerConfig::default()
        };
        let mgr = SessionManager::in_memory(cfg).await.unwrap();
        let (tx, _rx) = mpsc::unbounded_channel();
        mgr.register_connection(1, "127.0.0.1", tx);
        let c1 = Caller { ip: "127.0.0.1".into(), connection: 1, ..Caller::default() };
        assert_eq!(
            mgr.call(
                &c1,
                &req("authRegister", vec![json!(""), json!("Alice"), json!("password123"), json!("alice@example.com")]),
            )
            .await,
            Outcome::Result(json!(true))
        );

        // Invalid username returns suggestedName + nameProblem (R1, matching finish_oidc_link)
        let Outcome::Result(bad_name) =
            mgr.finish_external_link("github", 101, "octocat", "octo@example.com", Some("bad name!")).await
        else {
            panic!("expected nameProblem result for invalid username");
        };
        assert_eq!(bad_name["suggestedName"], "octocat");
        assert!(bad_name["nameProblem"].as_str().is_some_and(|s| !s.is_empty()));
        // Admin reserved (case-insensitive) returns suggestedName + nameProblem
        let Outcome::Result(reserved_name) =
            mgr.finish_external_link("github", 101, "octocat", "octo@example.com", Some("admin")).await
        else {
            panic!("expected nameProblem result for reserved username");
        };
        assert_eq!(reserved_name["suggestedName"], "octocat");
        assert!(reserved_name["nameProblem"].as_str().is_some_and(|s| s.contains("reserved")));
        // Existing account (case-insensitive) returns suggestedName + nameProblem
        let Outcome::Result(taken_name) =
            mgr.finish_external_link("github", 101, "octocat", "octo@example.com", Some("alice")).await
        else {
            panic!("expected nameProblem result for taken username");
        };
        assert_eq!(taken_name["suggestedName"], "octocat");
        assert!(taken_name["nameProblem"].as_str().is_some_and(|s| s.contains("taken")));

        // rpc_github_finish keeps oauth_states[state] and returns resume on nameProblem retry (R1)
        let retry_state = "gh-state-retry".to_string();
        mgr.live.lock().unwrap().oauth_states.insert(
            retry_state.clone(),
            OAuthState {
                provider: "github".into(),
                created_at: now_ms(),
                nonce: None,
                resume_secret: Some("resume-retry".into()),
                verified_id: Some("101".into()),
                verified_login: Some("octocat".into()),
                verified_email: Some("octo@example.com".into()),
                verified_email_verified: false,
                verified_groups: Vec::new(),
                verified_id_token: None,
                verified_id_token_exp: 0,
            },
        );
        let Outcome::Result(retry_res) =
            mgr.call(&c1, &req("githubFinish", vec![json!(retry_state), json!("resume-retry"), json!("alice")])).await
        else {
            panic!("expected nameProblem result on githubFinish retry");
        };
        assert_eq!(retry_res["suggestedName"], "octocat");
        assert_eq!(retry_res["resume"], "resume-retry");
        assert!(retry_res["nameProblem"].as_str().is_some());
        assert!(mgr.live.lock().unwrap().oauth_states.contains_key("gh-state-retry"));
        // Subsequent retry with a free valid name completes and consumes state
        let Outcome::Result(retry_ok) = mgr
            .call(&c1, &req("githubFinish", vec![json!(retry_state), json!("resume-retry"), json!("OctoCat2")]))
            .await
        else {
            panic!("expected githubFinish success on rename retry");
        };
        assert_eq!(retry_ok["userName"], "OctoCat2");
        assert!(!mgr.live.lock().unwrap().oauth_states.contains_key("gh-state-retry"));

        // Closed registration rejects unallowlisted new account
        mgr.set_setting_raw("registration", "closed", "Owner").await;
        assert!(matches!(
            mgr.finish_external_link("github", 102, "newbie", "newbie@example.com", Some("Newbie")).await,
            Outcome::Error { code: NOT_AUTHORIZED, .. }
        ));
        // Allowlisted new account succeeds
        sqlx::query(
            "INSERT INTO `allow_entry` (`name`, `email`, `note`, `addedBy`, `addedAt`) VALUES ('Newbie', NULL, 'ok', 'Owner', 1)",
        )
        .execute(&mgr.admin)
        .await
        .unwrap();
        let Outcome::Result(created) =
            mgr.finish_external_link("github", 102, "newbie", "newbie@example.com", Some("Newbie")).await
        else {
            panic!("expected allowlisted account creation");
        };
        assert_eq!(created["userName"], "Newbie");

        // Consumed state is removed from oauth_states on rpc_github_finish completion
        let state = "gh-state-consume".to_string();
        mgr.live.lock().unwrap().oauth_states.insert(
            state.clone(),
            OAuthState {
                provider: "github".into(),
                created_at: now_ms(),
                nonce: None,
                resume_secret: Some("resume-ok".into()),
                verified_id: Some("102".into()),
                verified_login: Some("newbie".into()),
                verified_email: Some("newbie@example.com".into()),
                verified_email_verified: false,
                verified_groups: Vec::new(),
                verified_id_token: None,
                verified_id_token_exp: 0,
            },
        );
        let Outcome::Result(finished) =
            mgr.call(&c1, &req("githubFinish", vec![json!(state), json!("resume-ok"), Value::Null])).await
        else {
            panic!("expected githubFinish success");
        };
        assert_eq!(finished["userName"], "Newbie");
        assert!(!mgr.live.lock().unwrap().oauth_states.contains_key("gh-state-consume"));
        // Replaying consumed state fails
        assert!(matches!(
            mgr.call(&c1, &req("githubFinish", vec![json!("gh-state-consume"), json!("resume-ok")])).await,
            Outcome::Error { code: INVALID_PARAMS, .. }
        ));
    }

    #[tokio::test]
    async fn session_methods_bind_to_connection_and_generate_server_sid() {
        let cfg = ServerConfig { accounts: true, admin_password: "secret".into(), ..ServerConfig::default() };
        let mgr = SessionManager::in_memory(cfg).await.unwrap();
        let (tx1, _rx1) = mpsc::unbounded_channel();
        let (tx2, _rx2) = mpsc::unbounded_channel();
        mgr.register_connection(1, "127.0.0.1", tx1);
        mgr.register_connection(2, "127.0.0.2", tx2);
        let c1 = Caller { ip: "127.0.0.1".into(), connection: 1, ..Caller::default() };
        let c2 = Caller { ip: "127.0.0.2".into(), connection: 2, ..Caller::default() };

        assert_eq!(
            mgr.call(
                &c1,
                &req("authRegister", vec![json!(""), json!("Alice"), json!("password123"), json!("alice@example.com")]),
            )
            .await,
            Outcome::Result(json!(true))
        );
        assert_eq!(
            mgr.call(
                &c2,
                &req("authRegister", vec![json!(""), json!("Bob"), json!("password123"), json!("bob@example.com")]),
            )
            .await,
            Outcome::Result(json!(true))
        );

        // Client-supplied SID is ignored
        assert_eq!(
            mgr.call(&c1, &req("connectUser", vec![json!("Alice"), json!("password123"), json!("chosen-alice")])).await,
            Outcome::Result(json!(true))
        );
        let alice_sid = mgr.live.lock().unwrap().by_connection.get(&1).cloned().unwrap();
        assert_ne!(alice_sid, "chosen-alice");

        // Second user attempting to reuse Alice's actual server SID cannot overwrite Alice's session
        assert_eq!(
            mgr.call(&c2, &req("connectUser", vec![json!("Bob"), json!("password123"), json!(alice_sid)])).await,
            Outcome::Result(json!(true))
        );
        let bob_sid = mgr.live.lock().unwrap().by_connection.get(&2).cloned().unwrap();
        assert_ne!(bob_sid, alice_sid);

        // connectAdmin also ignores client-supplied SID
        let (tx3, _rx3) = mpsc::unbounded_channel();
        mgr.register_connection(3, "127.0.0.3", tx3);
        let c3 = Caller { ip: "127.0.0.3".into(), connection: 3, ..Caller::default() };
        assert_eq!(
            mgr.call(&c3, &req("connectAdmin", vec![json!("secret"), json!(alice_sid)])).await,
            Outcome::Result(json!(true))
        );
        let admin_sid = mgr.live.lock().unwrap().by_connection.get(&3).cloned().unwrap();
        assert_ne!(admin_sid, alice_sid);

        // sessionGetRestoreToken, sessionUserName, disconnectSession, playerLogout ignore params[0]
        let Outcome::Result(Value::String(alice_tok)) =
            mgr.call(&c1, &req("sessionGetRestoreToken", vec![json!(bob_sid)])).await
        else {
            panic!("expected alice restore token");
        };
        let Outcome::Result(Value::String(bob_tok)) =
            mgr.call(&c2, &req("sessionGetRestoreToken", vec![json!(alice_sid)])).await
        else {
            panic!("expected bob restore token");
        };
        assert_ne!(alice_tok, bob_tok);
        assert_eq!(mgr.call(&c2, &req("sessionUserName", vec![json!(alice_sid)])).await, Outcome::Result(json!("Bob")));
        // Bob calling disconnectSession/playerLogout with Alice's SID logs out Bob only
        assert_eq!(
            mgr.call(&c2, &req("disconnectSession", vec![json!(alice_sid)])).await,
            Outcome::Result(json!(true))
        );
        assert!(mgr.is_online("Alice"));
        assert!(!mgr.is_online("Bob"));

        assert_eq!(mgr.call(&c3, &req("playerLogout", vec![json!(alice_sid)])).await, Outcome::Result(json!(true)));
        assert!(mgr.is_online("Alice"));
        assert!(!mgr.live.lock().unwrap().by_connection.contains_key(&3));
    }

    #[tokio::test]
    async fn connect_user_enforces_account_status_and_revokes_tokens() {
        let cfg = ServerConfig { accounts: true, trusted_header: Some("X-User".into()), ..ServerConfig::default() };
        let mgr = SessionManager::in_memory(cfg).await.unwrap();
        let (tx1, _rx1) = mpsc::unbounded_channel();
        mgr.register_connection(1, "127.0.0.1", tx1);
        let c1 = Caller { ip: "127.0.0.1".into(), connection: 1, ..Caller::default() };

        assert_eq!(
            mgr.call(
                &c1,
                &req("authRegister", vec![json!(""), json!("Alice"), json!("password123"), json!("alice@example.com")]),
            )
            .await,
            Outcome::Result(json!(true))
        );
        assert_eq!(
            mgr.call(&c1, &req("connectUser", vec![json!("Alice"), json!("password123")])).await,
            Outcome::Result(json!(true))
        );
        let Outcome::Result(Value::String(restore)) = mgr.call(&c1, &req("sessionGetRestoreToken", vec![])).await
        else {
            panic!("expected restore");
        };
        let Outcome::Result(Value::String(remember)) = mgr.call(&c1, &req("authRememberLogin", vec![])).await else {
            panic!("expected remember");
        };

        // Lock revokes restore token and blocks password, remember, restore, and SSO logins
        mgr.set_locked("Alice", 30).await;
        assert!(!mgr.live.lock().unwrap().restore_tokens.contains_key(&restore));
        assert!(matches!(
            mgr.call(&c1, &req("connectUser", vec![json!("Alice"), json!("password123")])).await,
            Outcome::Error { code: NOT_AUTHORIZED, .. }
        ));
        assert!(matches!(
            mgr.call(
                &c1,
                &req(
                    "connectUser",
                    vec![json!("Alice"), json!(""), json!(""), json!(""), json!(""), json!(""), json!(remember)]
                ),
            )
            .await,
            Outcome::Error { code: NOT_AUTHORIZED, .. }
        ));
        let sso =
            Caller { ip: "127.0.0.1".into(), connection: 1, signed_on: Some("Alice".into()), ..Caller::default() };
        assert!(matches!(
            mgr.call(&sso, &req("connectUser", vec![json!("Alice")])).await,
            Outcome::Error { code: NOT_AUTHORIZED, .. }
        ));

        // Unlock, login again, then deactivate: revokes restore tokens and clears remembered_login
        mgr.set_locked("Alice", 0).await;
        assert_eq!(
            mgr.call(&c1, &req("connectUser", vec![json!("Alice"), json!("password123")])).await,
            Outcome::Result(json!(true))
        );
        let Outcome::Result(Value::String(restore2)) = mgr.call(&c1, &req("sessionGetRestoreToken", vec![])).await
        else {
            panic!("expected restore2");
        };
        mgr.set_active("Alice", false).await;
        assert!(!mgr.live.lock().unwrap().restore_tokens.contains_key(&restore2));
        let rem_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM remembered_login WHERE name = 'Alice'")
            .fetch_one(&mgr.accounts)
            .await
            .unwrap();
        assert_eq!(rem_count, 0);
        assert!(matches!(
            mgr.call(&sso, &req("connectUser", vec![json!("Alice")])).await,
            Outcome::Error { code: NOT_AUTHORIZED, .. }
        ));

        // Reactivate, get restore token, reset password -> revokes restore token
        mgr.set_active("Alice", true).await;
        assert_eq!(
            mgr.call(&c1, &req("connectUser", vec![json!("Alice"), json!("password123")])).await,
            Outcome::Result(json!(true))
        );
        let Outcome::Result(Value::String(restore3)) = mgr.call(&c1, &req("sessionGetRestoreToken", vec![])).await
        else {
            panic!("expected restore3");
        };
        assert_eq!(
            mgr.call(&c1, &req("authSendTokenToEmail", vec![json!(""), json!("alice@example.com")])).await,
            Outcome::Result(json!(true))
        );
        let code = mgr.live.lock().unwrap().reset_codes.get("alice@example.com").unwrap().code.clone();
        assert_eq!(
            mgr.call(
                &c1,
                &req(
                    "authResetPassword",
                    vec![json!(""), json!("alice@example.com"), json!(code), json!("newpassword123")]
                ),
            )
            .await,
            Outcome::Result(json!(true))
        );
        assert!(!mgr.live.lock().unwrap().restore_tokens.contains_key(&restore3));

        // Delete account revokes restore tokens
        assert_eq!(
            mgr.call(&c1, &req("connectUser", vec![json!("Alice"), json!("newpassword123")])).await,
            Outcome::Result(json!(true))
        );
        let Outcome::Result(Value::String(restore4)) = mgr.call(&c1, &req("sessionGetRestoreToken", vec![])).await
        else {
            panic!("expected restore4");
        };
        mgr.delete_account_data("Alice", "gone").await;
        assert!(!mgr.live.lock().unwrap().restore_tokens.contains_key(&restore4));
    }

    #[tokio::test]
    async fn profile_set_look_validates_free_perks_and_career_unlocks() {
        let mgr = SessionManager::in_memory(ServerConfig { accounts: true, ..ServerConfig::default() }).await.unwrap();
        let career_pool = SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await.unwrap();
        sqlx::query(
            "CREATE TABLE unlocks (user TEXT NOT NULL, kind TEXT NOT NULL, item TEXT NOT NULL, at INTEGER NOT NULL)",
        )
        .execute(&career_pool)
        .await
        .unwrap();
        sqlx::query("INSERT INTO unlocks (user, kind, item, at) VALUES ('alice', 'avatar', 'career-mage', 1)")
            .execute(&career_pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO unlocks (user, kind, item, at) VALUES ('alice', 'title', 'champion', 1)")
            .execute(&career_pool)
            .await
            .unwrap();
        mgr.set_career(career_pool);

        let (tx, _rx) = mpsc::unbounded_channel();
        mgr.register_connection(1, "127.0.0.1", tx);
        let c1 = Caller { ip: "127.0.0.1".into(), connection: 1, ..Caller::default() };
        assert_eq!(
            mgr.call(
                &c1,
                &req("authRegister", vec![json!(""), json!("Alice"), json!("password123"), json!("alice@example.com")]),
            )
            .await,
            Outcome::Result(json!(true))
        );
        assert_eq!(
            mgr.call(&c1, &req("connectUser", vec![json!("Alice"), json!("password123")])).await,
            Outcome::Result(json!(true))
        );
        sqlx::query("INSERT INTO perks (account, kind, item, granted_at, payment_id) VALUES ('Alice', 'playmat', 'patron', 1, 0)")
            .execute(&mgr.support)
            .await
            .unwrap();
        sqlx::query("INSERT INTO perks (account, kind, item, granted_at, payment_id) VALUES ('Alice', 'pet', 'party-corgi', 1, 0)")
            .execute(&mgr.support)
            .await
            .unwrap();

        let Outcome::Result(kept) = mgr
            .call(
                &c1,
                &req(
                    "profileSetLook",
                    vec![json!({
                        "sleeve": "#20302b",
                        "cloth": "patron",
                        "avatar": "career-mage",
                        "frame": "unowned-frame",
                        "title": "champion",
                        "flair": "unowned-flair",
                        "pet": "party-corgi"
                    })],
                ),
            )
            .await
        else {
            panic!("expected profileSetLook result");
        };
        assert_eq!(kept["sleeve"], "#20302b");
        assert_eq!(kept["cloth"], "patron");
        assert_eq!(kept["avatar"], "career-mage");
        assert!(kept["frame"].is_null());
        assert_eq!(kept["title"], "champion");
        assert!(kept["flair"].is_null());
        assert_eq!(kept["pet"], "party-corgi");

        // Unowned sleeve/cloth are dropped; free cloth is kept
        let Outcome::Result(kept2) = mgr
            .call(
                &c1,
                &req("profileSetLook", vec![json!({"sleeve": "secret-sleeve", "cloth": "green", "pet": "stolen-pet"})]),
            )
            .await
        else {
            panic!("expected profileSetLook result");
        };
        assert!(kept2["sleeve"].is_null());
        assert_eq!(kept2["cloth"], "green");
        assert!(kept2["pet"].is_null());
    }

    #[tokio::test]
    async fn rate_limits_auth_and_length_caps_on_email_error_and_feedback() {
        let mgr = SessionManager::in_memory(ServerConfig { accounts: true, ..ServerConfig::default() }).await.unwrap();
        let anon = Caller { ip: "10.0.0.1".into(), connection: 1, ..Caller::default() };

        // sendFeedback rejects unauthenticated caller even if params[1] supplies a user name
        assert!(matches!(
            mgr.call(
                &anon,
                &req(
                    "sendFeedback",
                    vec![json!(""), json!("Spoofed"), json!("t"), json!("bug"), json!("m"), json!("c")]
                )
            )
            .await,
            Outcome::Error { code: NOT_AUTHORIZED, .. }
        ));

        // Authenticated sendFeedback truncates oversized fields
        let (tx, _rx) = mpsc::unbounded_channel();
        mgr.register_connection(2, "10.0.0.2", tx);
        let c2 = Caller { ip: "10.0.0.2".into(), connection: 2, ..Caller::default() };
        assert_eq!(
            mgr.call(
                &c2,
                &req("authRegister", vec![json!(""), json!("Bob"), json!("password123"), json!("bob@example.com")]),
            )
            .await,
            Outcome::Result(json!(true))
        );
        assert_eq!(
            mgr.call(&c2, &req("connectUser", vec![json!("Bob"), json!("password123")])).await,
            Outcome::Result(json!(true))
        );
        let huge = "x".repeat(8000);
        assert_eq!(
            mgr.call(
                &c2,
                &req("sendFeedback", vec![json!(""), json!("Bob"), json!(huge), json!(huge), json!(huge), json!(huge)])
            )
            .await,
            Outcome::Result(json!(true))
        );
        let (t_len, k_len, m_len, ctx_len): (i64, i64, i64, i64) = sqlx::query_as(
            "SELECT length(title), length(type), length(message), length(context) FROM admin_feedback LIMIT 1",
        )
        .fetch_one(&mgr.admin)
        .await
        .unwrap();
        assert_eq!(t_len, FEEDBACK_MAX_TITLE_BYTES as i64);
        assert_eq!(k_len, FEEDBACK_MAX_KIND_BYTES as i64);
        assert_eq!(m_len, FEEDBACK_MAX_BODY_BYTES as i64);
        assert_eq!(ctx_len, FEEDBACK_MAX_BODY_BYTES as i64);

        // authSendTokenToEmail rate-limits per email and per IP
        for _ in 0..RESET_EMAIL_PER_HOUR {
            assert_eq!(
                mgr.call(&anon, &req("authSendTokenToEmail", vec![json!(""), json!("bob@example.com")])).await,
                Outcome::Result(json!(true))
            );
        }
        assert!(matches!(
            mgr.call(&anon, &req("authSendTokenToEmail", vec![json!(""), json!("bob@example.com")])).await,
            Outcome::Error { code: RATE_LIMITED, .. }
        ));
        let other_ip = Caller { ip: "10.0.0.9".into(), connection: 9, ..Caller::default() };
        assert!(matches!(
            mgr.call(&other_ip, &req("authSendTokenToEmail", vec![json!(""), json!("bob@example.com")])).await,
            Outcome::Error { code: RATE_LIMITED, .. }
        ));
        let ip_test = Caller { ip: "10.0.0.20".into(), connection: 20, ..Caller::default() };
        for i in 0..RESET_EMAIL_IP_PER_HOUR {
            assert_eq!(
                mgr.call(&ip_test, &req("authSendTokenToEmail", vec![json!(""), json!(format!("u{i}@example.com"))]))
                    .await,
                Outcome::Result(json!(true))
            );
        }
        assert!(matches!(
            mgr.call(&ip_test, &req("authSendTokenToEmail", vec![json!(""), json!("extra@example.com")])).await,
            Outcome::Error { code: RATE_LIMITED, .. }
        ));

        // clientReportError caps fields to 4 KB and rate-limits per IP
        assert_eq!(
            mgr.call(
                &anon,
                &req("clientReportError", vec![json!({"message": huge, "stack": huge, "context": huge, "path": huge})]),
            )
            .await,
            Outcome::Result(json!(true))
        );
        let (msg_len, stack_len, ctx_len2): (i64, i64, i64) =
            sqlx::query_as("SELECT length(message), length(stack), length(context) FROM admin_client_error LIMIT 1")
                .fetch_one(&mgr.admin)
                .await
                .unwrap();
        assert_eq!(msg_len, CLIENT_ERROR_MAX_BYTES as i64);
        assert_eq!(stack_len, CLIENT_ERROR_MAX_BYTES as i64);
        assert_eq!(ctx_len2, CLIENT_ERROR_MAX_BYTES as i64);
        for _ in 1..CLIENT_ERROR_PER_HOUR {
            assert_eq!(
                mgr.call(&anon, &req("clientReportError", vec![json!({"message": "boom"})])).await,
                Outcome::Result(json!(true))
            );
        }
        assert!(matches!(
            mgr.call(&anon, &req("clientReportError", vec![json!({"message": "boom"})])).await,
            Outcome::Error { code: RATE_LIMITED, .. }
        ));
    }

    #[tokio::test]
    async fn admin_accounts_moderator_cannot_search_by_email() {
        let mgr = SessionManager::in_memory(ServerConfig {
            accounts: true,
            owner: "Owner".into(),
            ..ServerConfig::default()
        })
        .await
        .unwrap();
        let owner = Caller {
            user: Some("Owner".into()),
            account: true,
            ip: "127.0.0.1".into(),
            connection: 1,
            ..Caller::default()
        };
        let mod_caller = Caller {
            user: Some("Mod".into()),
            account: true,
            ip: "127.0.0.2".into(),
            connection: 2,
            ..Caller::default()
        };
        for (u, e) in [("Alice", "secret-domain@hidden.org"), ("Mod", "mod@example.com")] {
            assert_eq!(
                mgr.call(&owner, &req("authRegister", vec![json!(""), json!(u), json!("password123"), json!(e)])).await,
                Outcome::Result(json!(true))
            );
        }
        assert!(matches!(
            mgr.call(&owner, &req("adminStaffGrant", vec![json!("Mod"), json!("moderator"), json!("help")])).await,
            Outcome::Result(_)
        ));
        // Moderator searching by email gets 0 results; searching by name works
        let Outcome::Result(mod_by_email) =
            mgr.call(&mod_caller, &req("adminAccounts", vec![json!("hidden.org"), json!(0)])).await
        else {
            panic!("expected mod adminAccounts");
        };
        assert_eq!(mod_by_email["total"], 0);
        let Outcome::Result(mod_by_name) =
            mgr.call(&mod_caller, &req("adminAccounts", vec![json!("alice"), json!(0)])).await
        else {
            panic!("expected mod adminAccounts");
        };
        assert_eq!(mod_by_name["total"], 1);
        // Admin searching by email finds Alice
        let Outcome::Result(admin_by_email) =
            mgr.call(&owner, &req("adminAccounts", vec![json!("hidden.org"), json!(0)])).await
        else {
            panic!("expected admin adminAccounts");
        };
        assert_eq!(admin_by_email["total"], 1);
    }

    #[tokio::test]
    async fn pass2_staff_role_requires_accounts_and_account_flag() {
        // Guest mode with owner set: non-admin caller claiming owner name is NOT staff
        let guest_mgr = SessionManager::in_memory(ServerConfig {
            accounts: false,
            owner: "Boss".into(),
            ..ServerConfig::default()
        })
        .await
        .unwrap();
        let spoof = Caller { user: Some("Boss".into()), account: false, ip: "127.0.0.1".into(), ..Caller::default() };
        assert_eq!(guest_mgr.staff_role_of(&spoof).await, None);
        let spoof_acc =
            Caller { user: Some("Boss".into()), account: true, ip: "127.0.0.1".into(), ..Caller::default() };
        assert_eq!(guest_mgr.staff_role_of(&spoof_acc).await, None);

        // Accounts mode with account=false cannot spoof owner
        let acc_mgr =
            SessionManager::in_memory(ServerConfig { accounts: true, owner: "Boss".into(), ..ServerConfig::default() })
                .await
                .unwrap();
        assert_eq!(acc_mgr.staff_role_of(&spoof).await, None);
        assert_eq!(acc_mgr.staff_role_of(&spoof_acc).await, Some(("owner", "Boss".into())));

        // Real admin flag still works regardless of accounts mode
        let admin = Caller { admin: true, ip: "127.0.0.1".into(), ..Caller::default() };
        assert_eq!(guest_mgr.staff_role_of(&admin).await, Some(("owner", "Admin".into())));
    }

    #[tokio::test]
    async fn pass2_oidc_rejects_insecure_endpoints_and_missing_jwks_uri() {
        assert!(is_safe_oidc_url("https://auth.example.com/authorize"));
        assert!(is_safe_oidc_url("http://localhost:8080/oauth/token"));
        assert!(is_safe_oidc_url("http://127.0.0.1:9000/jwks"));
        assert!(is_safe_oidc_url("http://[::1]:9000/jwks"));
        assert!(!is_safe_oidc_url("http://auth.example.com/authorize"));
        assert!(!is_safe_oidc_url("javascript:alert(1)"));
        assert!(!is_safe_oidc_url("data:text/html,hi"));
        assert!(!is_safe_oidc_url("not-a-url"));

        // Discovery returning insecure http:// endpoint is rejected
        let (bad_addr, bad_srv) = spawn_mock_http(|_method, _path, _auth, _body| {
            (
                200,
                json!({
                    "issuer": "https://issuer.example",
                    "authorization_endpoint": "http://evil.example/auth",
                    "token_endpoint": "https://issuer.example/token",
                    "jwks_uri": "https://issuer.example/jwks"
                })
                .to_string(),
            )
        })
        .await;
        let bad_mgr = SessionManager::in_memory(ServerConfig {
            accounts: true,
            oidc_issuer: Some(format!("http://{bad_addr}/.well-known/openid-configuration")),
            oidc_client_id: Some("cid".into()),
            ..ServerConfig::default()
        })
        .await
        .unwrap();
        assert!(bad_mgr.fetch_oidc_discovery().await.is_err());
        bad_srv.abort();

        // Missing jwks_uri fails closed when an id_token is returned, and consumes oauth_states[state]
        let fake_hdr = base64url_encode(br#"{"alg":"RS256","typ":"JWT"}"#);
        let fake_pay = base64url_encode(
            json!({
                "iss": "https://issuer.example",
                "aud": "cid",
                "sub": "u1",
                "exp": (now_ms() / 1000) + 3600,
                "nonce": "n1"
            })
            .to_string()
            .as_bytes(),
        );
        let fake_jwt = format!("{fake_hdr}.{fake_pay}.sig");
        let (addr, srv) = spawn_mock_http(move |method, path, _auth, _body| {
            if method == "GET" && path == "/.well-known/openid-configuration" {
                (
                    200,
                    json!({
                        "issuer": "https://issuer.example",
                        "authorization_endpoint": "/auth",
                        "token_endpoint": "/token"
                    })
                    .to_string(),
                )
            } else {
                (200, json!({"access_token": "at", "id_token": fake_jwt}).to_string())
            }
        })
        .await;
        let mgr = SessionManager::in_memory(ServerConfig {
            accounts: true,
            oidc_issuer: Some(format!("http://{addr}/.well-known/openid-configuration")),
            oidc_client_id: Some("cid".into()),
            ..ServerConfig::default()
        })
        .await
        .unwrap();
        mgr.live.lock().unwrap().oauth_states.insert(
            "st-no-jwks".into(),
            OAuthState {
                provider: "oidc".into(),
                created_at: now_ms(),
                nonce: Some("n1".into()),
                resume_secret: None,
                verified_id: None,
                verified_login: None,
                verified_email: None,
                verified_email_verified: false,
                verified_groups: Vec::new(),
                verified_id_token: None,
                verified_id_token_exp: 0,
            },
        );
        let c1 = Caller { ip: "127.0.0.1".into(), connection: 1, ..Caller::default() };
        let res = mgr.call(&c1, &req("oidcFinish", vec![json!("st-no-jwks"), json!("code-1")])).await;
        assert!(matches!(res, Outcome::Error { code: INVALID_PARAMS, .. }));
        assert!(!mgr.live.lock().unwrap().oauth_states.contains_key("st-no-jwks"));
        srv.abort();
    }

    #[tokio::test]
    async fn pass2_env_access_allowlist_and_verified_email_rule() {
        let dir = std::env::temp_dir().join(format!("playmat-allow-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("allow.txt");
        std::fs::write(&file, "# comment\nCarol\ndave@example.com # inline\n").unwrap();
        assert_eq!(parse_allowlist_env("Alice, Bob@Example.COM "), vec!["alice", "bob@example.com"]);
        assert_eq!(parse_allowlist_env(&format!("@{}", file.display())), vec!["carol", "dave@example.com"]);
        let _ = std::fs::remove_dir_all(&dir);

        let mgr = SessionManager::in_memory(ServerConfig {
            accounts: true,
            access_mode: "allowlist".into(),
            allowlist: vec!["carol".into(), "dave@example.com".into()],
            ..ServerConfig::default()
        })
        .await
        .unwrap();
        assert_eq!(mgr.current_access_mode().await, "allowlist");
        // Username match works without email verification
        assert!(mgr.is_allowlisted("Carol").await);

        // Register Dave with allowlisted email, NOT yet verified
        let c1 = Caller { ip: "127.0.0.1".into(), connection: 1, ..Caller::default() };
        assert_eq!(
            mgr.call(
                &c1,
                &req("authRegister", vec![json!(""), json!("Dave"), json!("password123"), json!("dave@example.com")]),
            )
            .await,
            Outcome::Result(json!(true))
        );
        // Unverified email does NOT pass is_allowlisted
        assert!(!mgr.is_allowlisted("Dave").await);
        // Once email is verified, allowlist passes
        sqlx::query("INSERT INTO email_verified (name, email, verifiedAt) VALUES ('Dave', 'dave@example.com', 1)")
            .execute(&mgr.accounts)
            .await
            .unwrap();
        assert!(mgr.is_allowlisted("Dave").await);
    }

    #[tokio::test]
    async fn pass2_oidc_link_policies_password_disable_invite_order_oauth_cap_reset_evict_and_shared_decks() {
        // 1. oidc_only and passwords_off reject password login (even with dummy restore/remember) and registration
        let locked_cfg = ServerConfig { accounts: true, oidc_only: true, ..ServerConfig::default() };
        let locked_mgr = SessionManager::in_memory(locked_cfg).await.unwrap();
        let c1 = Caller { ip: "127.0.0.1".into(), connection: 1, ..Caller::default() };
        assert!(matches!(
            locked_mgr
                .call(
                    &c1,
                    &req(
                        "authRegister",
                        vec![json!(""), json!("Alice"), json!("password123"), json!("alice@example.com")],
                    ),
                )
                .await,
            Outcome::Error { code: NOT_AUTHORIZED, .. }
        ));
        assert!(matches!(
            locked_mgr
                .call(
                    &c1,
                    &req(
                        "connectUser",
                        vec![
                            json!("Alice"),
                            json!("password123"),
                            json!(""),
                            json!("dummy-restore"),
                            Value::Null,
                            Value::Null,
                            json!("dummy-remember"),
                        ],
                    ),
                )
                .await,
            Outcome::Error { code: NOT_AUTHORIZED, .. }
        ));

        // 2. finish_oidc_link enforces registration/allowlist and active/locked status
        let mgr = SessionManager::in_memory(ServerConfig {
            accounts: true,
            owner: "Owner".into(),
            github_client_id: Some("gh".into()),
            ..ServerConfig::default()
        })
        .await
        .unwrap();
        let (tx1, mut rx1) = mpsc::unbounded_channel();
        mgr.register_connection(1, "127.0.0.1", tx1);
        mgr.set_setting_raw("registration", "closed", "Owner").await;
        assert!(matches!(
            mgr.finish_oidc_link("st", "sub-1", "NewUser", "nu@example.com", false, Some("NewUser"), None, 0, false)
                .await,
            Outcome::Error { code: NOT_AUTHORIZED, .. }
        ));
        // Existing account created while open, then deactivated -> finish_oidc_link rejects
        mgr.set_setting_raw("registration", "open", "Owner").await;
        let Outcome::Result(linked) = mgr
            .finish_oidc_link("st", "sub-2", "Alice", "alice@example.com", true, Some("Alice"), None, 0, false)
            .await
        else {
            panic!("expected oidc link creation");
        };
        assert_eq!(linked["userName"], "Alice");
        mgr.set_active("Alice", false).await;
        assert!(matches!(
            mgr.finish_oidc_link("st", "sub-2", "Alice", "alice@example.com", true, None, None, 0, false).await,
            Outcome::Error { code: NOT_AUTHORIZED, .. }
        ));
        mgr.set_active("Alice", true).await;

        // 3. authRegister checks conflict BEFORE consuming invite
        mgr.set_setting_raw("registration", "closed", "Owner").await;
        sqlx::query(
            "INSERT INTO `invite` (`code`, `note`, `createdBy`, `createdAt`, `expiresAt`, `maxUses`, `uses`, `revoked`, `usedBy`) \
             VALUES ('inv-1', 'one', 'Owner', 1, 0, 1, 0, 0, '')",
        )
        .execute(&mgr.admin)
        .await
        .unwrap();
        assert!(matches!(
            mgr.call(
                &c1,
                &req(
                    "authRegister",
                    vec![json!(""), json!("Alice"), json!("password123"), json!("other@example.com"), json!("inv-1")],
                ),
            )
            .await,
            Outcome::Error { code: INVALID_PARAMS, .. }
        ));
        let uses_after_conflict: i64 = sqlx::query_scalar("SELECT `uses` FROM `invite` WHERE `code` = 'inv-1'")
            .fetch_one(&mgr.admin)
            .await
            .unwrap();
        assert_eq!(uses_after_conflict, 0);

        // 4. authResetPassword evicts active session
        mgr.set_setting_raw("registration", "open", "Owner").await;
        assert_eq!(
            mgr.call(
                &c1,
                &req("authRegister", vec![json!(""), json!("Bob"), json!("password123"), json!("bob@example.com")]),
            )
            .await,
            Outcome::Result(json!(true))
        );
        assert_eq!(
            mgr.call(&c1, &req("connectUser", vec![json!("Bob"), json!("password123")])).await,
            Outcome::Result(json!(true))
        );
        while rx1.try_recv().is_ok() {}
        assert_eq!(
            mgr.call(&c1, &req("authSendTokenToEmail", vec![json!(""), json!("bob@example.com")])).await,
            Outcome::Result(json!(true))
        );
        let code = mgr.live.lock().unwrap().reset_codes.get("bob@example.com").unwrap().code.clone();
        assert_eq!(
            mgr.call(
                &c1,
                &req(
                    "authResetPassword",
                    vec![json!(""), json!("bob@example.com"), json!(code), json!("newpassword123")],
                ),
            )
            .await,
            Outcome::Result(json!(true))
        );
        assert!(!mgr.is_online("Bob"));
        match rx1.try_recv().expect("reset password should evict active session") {
            PushEvent::Close { code, reason } => {
                assert_eq!(code, 4000);
                assert_eq!(reason, "passwordReset");
            }
            _ => panic!("expected Close event"),
        }

        // 5. sharedDecks runtime setting enforced
        let bob = Caller {
            user: Some("Bob".into()),
            account: true,
            ip: "127.0.0.1".into(),
            connection: 1,
            ..Caller::default()
        };
        mgr.set_setting_raw("sharedDecks", "off", "Owner").await;
        assert!(matches!(
            mgr.call(&bob, &req("deckShareSet", vec![json!("d1"), json!(true)])).await,
            Outcome::Error { code: INVALID_PARAMS, .. }
        ));
        assert!(matches!(
            mgr.call(&bob, &req("deckSharedList", vec![])).await,
            Outcome::Error { code: INVALID_PARAMS, .. }
        ));
        assert!(matches!(
            mgr.call(&bob, &req("deckSharedGet", vec![json!("Bob"), json!("d1")])).await,
            Outcome::Error { code: INVALID_PARAMS, .. }
        ));

        // 6. oauth_states prunes expired entries and caps pending states
        {
            let mut live = mgr.live.lock().unwrap();
            let now = now_ms();
            live.oauth_states.clear();
            live.oauth_states.insert(
                "expired".into(),
                OAuthState {
                    provider: "github".into(),
                    created_at: now - CODE_TTL_MS - 1000,
                    nonce: None,
                    resume_secret: None,
                    verified_id: None,
                    verified_login: None,
                    verified_email: None,
                    verified_email_verified: false,
                    verified_groups: Vec::new(),
                    verified_id_token: None,
                    verified_id_token_exp: 0,
                },
            );
            for i in 0..MAX_OAUTH_STATES {
                live.oauth_states.insert(
                    format!("s{i}"),
                    OAuthState {
                        provider: "github".into(),
                        created_at: now,
                        nonce: None,
                        resume_secret: None,
                        verified_id: None,
                        verified_login: None,
                        verified_email: None,
                        verified_email_verified: false,
                        verified_groups: Vec::new(),
                        verified_id_token: None,
                        verified_id_token_exp: 0,
                    },
                );
            }
        }
        assert!(matches!(mgr.call(&c1, &req("githubStart", vec![])).await, Outcome::Error { code: RATE_LIMITED, .. }));
        assert!(!mgr.live.lock().unwrap().oauth_states.contains_key("expired"));

        // 7. set_muted and set_locked clamp huge minutes without overflow
        assert!(mgr.set_muted("Bob", i64::MAX).await);
        assert!(mgr.set_locked("Bob", i64::MAX).await);
        let max_expected = now_ms() + MAX_MODERATION_MINUTES * 60_000 + 60_000;
        let live = mgr.live.lock().unwrap();
        assert!(live.muted_memory["bob"] <= max_expected);
        assert!(live.locked_memory["bob"] <= max_expected);
    }
}
