//! Players' own card art (docs/rust/CardArt.md): one uploaded picture per card name and account, which everyone at the
//! table sees on that player's cards. The `CardArt` group (`cardArtUpload`, `cardArtRemove`, `cardArtOf`,
//! `adminCardArt`, `adminCardArtRemove`), on the same SQLite file as Java's `CardArtStore` (db/card_art.db), with the
//! same rules. The gateway serves the pictures themselves at `GET /card-art/<id>`.
//!
//! A picture's id is the SHA-256 of its bytes, so its address never changes meaning and browsers keep it for good; two
//! cards (or players) with the same picture share it, and it goes when the last of them lets go of it.

use crate::session::{base64_decode, sha256_hex, SessionManager};
use playmat_protocol::handlers::Caller;
use playmat_protocol::jsonrpc::{Outcome, Request, INTERNAL_ERROR, INVALID_PARAMS, METHOD_NOT_FOUND, NOT_AUTHORIZED};
use serde_json::{json, Value};
use sqlx::sqlite::{SqliteConnectOptions, SqlitePool, SqlitePoolOptions};
use sqlx::{Row, Sqlite, Transaction};
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tracing::warn;

pub const METHODS: [&str; 5] = ["cardArtUpload", "cardArtRemove", "cardArtOf", "adminCardArt", "adminCardArtRemove"];

/// the admin setting (`on`, the default, or `off`)
pub const SETTING: &str = "cardArt";
/// ...as Java's RuntimeSettings stores it in db/web_admin.db; both servers read it afresh
pub const STORED_SETTING: &str = "runtime.cardArt";
pub const MAX_BYTES: usize = 512 * 1024;
/// pictures one account can keep
pub const MAX_PICTURES: i64 = 200;
/// the longest and shortest side a picture may have, in pixels
pub const MAX_SIDE: u32 = 1600;
pub const MIN_SIDE: u32 = 100;
const MAX_CARD_CHARS: usize = 200;
/// names asked about at once, as `profileLooks`
const MAX_NAMES: usize = 16;
/// uploads the staff list shows, newest first
const MAX_LISTED: i64 = 500;
const OFF: &str = "Card art uploads are off on this server";

const SCHEMA: [&str; 3] = [
    "CREATE TABLE IF NOT EXISTS card_art (account TEXT NOT NULL COLLATE NOCASE, card TEXT NOT NULL, \
     picture TEXT NOT NULL, full_card INTEGER NOT NULL, updated_at INTEGER NOT NULL, PRIMARY KEY (account, card))",
    "CREATE INDEX IF NOT EXISTS card_art_by_picture ON card_art (picture)",
    "CREATE TABLE IF NOT EXISTS pictures (id TEXT PRIMARY KEY, type TEXT NOT NULL, bytes BLOB NOT NULL)",
];

const COLUMNS: &str = "SELECT a.account, a.card, a.picture, a.full_card, a.updated_at, length(p.bytes) \
                       FROM card_art a JOIN pictures p ON p.id = a.picture";

pub struct CardArtStore {
    pool: SqlitePool,
}

/// An RPC error: its code and what the player reads.
pub type Failed = (i64, String);

fn store_error(e: sqlx::Error) -> Failed {
    warn!("card art: {e}");
    (INTERNAL_ERROR, "Card art can't be stored on this server right now".into())
}

fn invalid(message: impl Into<String>) -> Failed {
    (INVALID_PARAMS, message.into())
}

impl CardArtStore {
    pub async fn open(path: &Path) -> anyhow::Result<CardArtStore> {
        if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
            std::fs::create_dir_all(dir)?;
        }
        let options =
            SqliteConnectOptions::new().filename(path).create_if_missing(true).busy_timeout(Duration::from_secs(10));
        Self::with(options, 4).await
    }

    pub async fn in_memory() -> anyhow::Result<CardArtStore> {
        Self::with(SqliteConnectOptions::new().in_memory(true), 1).await
    }

    async fn with(options: SqliteConnectOptions, connections: u32) -> anyhow::Result<CardArtStore> {
        let pool = SqlitePoolOptions::new().max_connections(connections).connect_with(options).await?;
        for statement in SCHEMA {
            sqlx::query(statement).execute(&pool).await?;
        }
        Ok(CardArtStore { pool })
    }

    /// A picture's type and bytes, for `GET /card-art/<id>`.
    pub async fn picture(&self, id: &str) -> Option<(String, Vec<u8>)> {
        if id.len() != 64 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let row = sqlx::query("SELECT type, bytes FROM pictures WHERE id = ?")
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(|e| warn!("card art picture: {e}"))
            .ok()??;
        Some((row.get(0), row.get(1)))
    }

    /// Keeps a picture for a card, in place of the account's earlier one.
    pub async fn upload(
        &self,
        account: &str,
        card: &str,
        bytes: &[u8],
        full_card: bool,
        now: i64,
        keep: bool,
    ) -> Result<Value, Failed> {
        let card = check_card(card)?;
        let kind = check_picture(bytes).map_err(invalid)?;
        let id = sha256_hex(bytes);
        // IMMEDIATE: the write lock up front, so the count can't go stale before the insert
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await.map_err(store_error)?;
        let others: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM card_art WHERE account = ? AND card <> ?")
            .bind(account)
            .bind(card)
            .fetch_one(&mut *tx)
            .await
            .map_err(store_error)?;
        if others >= MAX_PICTURES {
            return Err(invalid(format!("An account can keep up to {MAX_PICTURES} pictures. Remove one first.")));
        }
        let before = picture_of(&mut tx, account, card).await?;
        sqlx::query("INSERT OR IGNORE INTO pictures (id, type, bytes) VALUES (?, ?, ?)")
            .bind(&id)
            .bind(kind)
            .bind(bytes)
            .execute(&mut *tx)
            .await
            .map_err(store_error)?;
        sqlx::query(
            "INSERT OR REPLACE INTO card_art (account, card, picture, full_card, updated_at) VALUES (?, ?, ?, ?, ?)",
        )
        .bind(account)
        .bind(card)
        .bind(&id)
        .bind(i64::from(full_card))
        .bind(now)
        .execute(&mut *tx)
        .await
        .map_err(store_error)?;
        if let Some(before) = before {
            drop_unused(&mut tx, &before).await?;
        }
        finish(tx, keep).await?;
        Ok(json!({"card": card, "picture": id, "fullCard": full_card, "size": bytes.len(), "updatedAt": now}))
    }

    async fn remove(&self, account: &str, card: &str, keep: bool) -> Result<bool, Failed> {
        let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await.map_err(store_error)?;
        let Some(before) = picture_of(&mut tx, account, card.trim()).await? else { return Ok(false) };
        sqlx::query("DELETE FROM card_art WHERE account = ? AND card = ?")
            .bind(account)
            .bind(card.trim())
            .execute(&mut *tx)
            .await
            .map_err(store_error)?;
        drop_unused(&mut tx, &before).await?;
        finish(tx, keep).await?;
        Ok(true)
    }

    /// Everything an account uploaded, gone for good (the account was deleted).
    pub async fn remove_all(&self, account: &str) {
        let done = async {
            let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await?;
            sqlx::query("DELETE FROM card_art WHERE account = ?").bind(account).execute(&mut *tx).await?;
            sqlx::query("DELETE FROM pictures WHERE id NOT IN (SELECT picture FROM card_art)")
                .execute(&mut *tx)
                .await?;
            tx.commit().await
        };
        if let Err(e) = done.await {
            warn!("Card art of {account} couldn't be deleted: {e}");
        }
    }

    /// An account's pictures by card name.
    pub async fn of(&self, account: &str) -> Result<Vec<Value>, Failed> {
        let rows = sqlx::query(&format!("{COLUMNS} WHERE a.account = ? ORDER BY a.card"))
            .bind(account)
            .fetch_all(&self.pool)
            .await
            .map_err(store_error)?;
        Ok(rows.iter().map(|row| entry(row, false)).collect())
    }

    /// For staff: the newest uploads, of one account or of everyone.
    async fn listed(&self, account: &str) -> Result<Vec<Value>, Failed> {
        let rows = sqlx::query(&format!(
            "{COLUMNS} WHERE ?1 = '' OR a.account = ?1 ORDER BY a.updated_at DESC, a.account, a.card LIMIT {MAX_LISTED}"
        ))
        .bind(account)
        .fetch_all(&self.pool)
        .await
        .map_err(store_error)?;
        Ok(rows.iter().map(|row| entry(row, true)).collect())
    }
}

async fn picture_of(tx: &mut Transaction<'_, Sqlite>, account: &str, card: &str) -> Result<Option<String>, Failed> {
    sqlx::query_scalar("SELECT picture FROM card_art WHERE account = ? AND card = ?")
        .bind(account)
        .bind(card)
        .fetch_optional(&mut **tx)
        .await
        .map_err(store_error)
}

async fn drop_unused(tx: &mut Transaction<'_, Sqlite>, picture: &str) -> Result<(), Failed> {
    sqlx::query("DELETE FROM pictures WHERE id = ?1 AND NOT EXISTS (SELECT 1 FROM card_art WHERE picture = ?1)")
        .bind(picture)
        .execute(&mut **tx)
        .await
        .map(|_| ())
        .map_err(store_error)
}

/// `keep`: commit the change (`rust`), or roll it back (`shadow`, where Java makes it)
async fn finish(tx: Transaction<'_, Sqlite>, keep: bool) -> Result<(), Failed> {
    if keep { tx.commit().await } else { tx.rollback().await }.map_err(store_error)
}

fn entry(row: &sqlx::sqlite::SqliteRow, with_account: bool) -> Value {
    let mut entry = json!({
        "card": row.get::<String, _>(1),
        "picture": row.get::<String, _>(2),
        "fullCard": row.get::<i64, _>(3) != 0,
        "size": row.get::<i64, _>(5),
        "updatedAt": row.get::<i64, _>(4),
    });
    if with_account {
        entry["account"] = json!(row.get::<String, _>(0));
    }
    entry
}

fn check_card(card: &str) -> Result<&str, Failed> {
    let card = card.trim();
    if card.is_empty() || card.chars().count() > MAX_CARD_CHARS || card.chars().any(char::is_control) {
        return Err(invalid("Which card is the picture for?"));
    }
    Ok(card)
}

/// The picture's type, from its own bytes: a still WebP or JPEG of a sensible size. Anything else is refused, whatever
/// the client called it, since other players' browsers will open it.
pub fn check_picture(bytes: &[u8]) -> Result<&'static str, String> {
    if bytes.len() > MAX_BYTES {
        return Err(format!("The picture is too large ({} KB, {} KB at most)", bytes.len() / 1024, MAX_BYTES / 1024));
    }
    let (kind, size) = match bytes {
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => ("image/webp", webp_size(bytes)),
        [0xff, 0xd8, 0xff, ..] => ("image/jpeg", jpeg_size(bytes)),
        _ => ("", None),
    };
    let Some((width, height)) = size else {
        return Err("The picture must be a WebP or JPEG image".into());
    };
    if width.max(height) > MAX_SIDE || width.min(height) < MIN_SIDE {
        return Err(format!("The picture's sides must be {MIN_SIDE} to {MAX_SIDE} pixels (it is {width} × {height})"));
    }
    Ok(kind)
}

fn webp_size(b: &[u8]) -> Option<(u32, u32)> {
    if b.len() < 30 {
        return None;
    }
    let at = |i: usize| u32::from(b[i]);
    match &b[12..16] {
        b"VP8 " if b[23..26] == [0x9d, 0x01, 0x2a] => {
            Some(((at(26) | at(27) << 8) & 0x3fff, (at(28) | at(29) << 8) & 0x3fff))
        }
        b"VP8L" if b[20] == 0x2f => {
            let bits = at(21) | at(22) << 8 | at(23) << 16 | at(24) << 24;
            Some(((bits & 0x3fff) + 1, (bits >> 14 & 0x3fff) + 1))
        }
        // the animation flag: a card holds still
        b"VP8X" if b[20] & 0x02 == 0 => {
            Some(((at(24) | at(25) << 8 | at(26) << 16) + 1, (at(27) | at(28) << 8 | at(29) << 16) + 1))
        }
        _ => None,
    }
}

fn jpeg_size(b: &[u8]) -> Option<(u32, u32)> {
    let mut i = 2;
    while i + 9 < b.len() {
        if b[i] != 0xff {
            return None;
        }
        let marker = b[i + 1];
        match marker {
            // fill bytes before a marker
            0xff => i += 1,
            // a frame header (C4, C8 and CC are tables)
            0xc0..=0xcf if !matches!(marker, 0xc4 | 0xc8 | 0xcc) => {
                let two = |at: usize| u32::from(b[at]) << 8 | u32::from(b[at + 1]);
                return Some((two(i + 7), two(i + 5)));
            }
            // the picture's data before any frame header
            0xd9 | 0xda => return None,
            _ => i += 2 + (usize::from(b[i + 2]) << 8 | usize::from(b[i + 3])),
        }
    }
    None
}

fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

fn text(params: &[Value], index: usize, name: &str) -> Result<String, Failed> {
    match params.get(index) {
        Some(Value::String(value)) => Ok(value.clone()),
        _ => Err(invalid(format!("{name} must be a string"))),
    }
}

impl SessionManager {
    /// Players can upload card art: the server has accounts, and staff haven't turned it off.
    pub async fn card_art_on(&self) -> bool {
        self.config.accounts && self.setting_value(STORED_SETTING).await.as_deref() != Some("off")
    }

    /// `keep`: make the change (`rust`), or leave it to Java (`shadow`)
    pub async fn card_art_call(&self, caller: &Caller, request: &Request, keep: bool) -> Outcome {
        match self.card_art(caller, request, keep).await {
            Ok(value) => Outcome::Result(value),
            Err(outcome) => outcome,
        }
    }

    async fn card_art(&self, caller: &Caller, request: &Request, keep: bool) -> Result<Value, Outcome> {
        let failed = |(code, message): Failed| Outcome::error(code, message);
        let p = &request.params;
        match request.method.as_str() {
            "cardArtUpload" => {
                let (account, _) = self.require_account(caller).await?;
                if !self.card_art_on().await {
                    return Err(Outcome::error(NOT_AUTHORIZED, OFF));
                }
                let card = text(p, 0, "card").map_err(failed)?;
                let data = text(p, 1, "data").map_err(failed)?;
                let full_card = p.get(2).and_then(Value::as_bool).unwrap_or(false);
                if data.len() > MAX_BYTES / 3 * 4 + 8 {
                    let message = format!("The picture is too large ({} KB at most)", MAX_BYTES / 1024);
                    return Err(Outcome::error(INVALID_PARAMS, message));
                }
                let bytes =
                    base64_decode(&data).ok_or_else(|| Outcome::error(INVALID_PARAMS, "The picture isn't base64"))?;
                self.card_art.upload(&account, &card, &bytes, full_card, now_ms(), keep).await.map_err(failed)
            }
            // works with uploads off too: a player can always take their own picture back
            "cardArtRemove" => {
                let (account, _) = self.require_account(caller).await?;
                let card = text(p, 0, "card").map_err(failed)?;
                self.card_art.remove(&account, &card, keep).await.map(Value::Bool).map_err(failed)
            }
            "cardArtOf" => {
                if self.session_user(caller).is_none() {
                    return Err(Outcome::error(NOT_AUTHORIZED, "Sign in first"));
                }
                let Some(names) = p.first().and_then(Value::as_array) else {
                    return Err(Outcome::error(INVALID_PARAMS, "names is a list of player names"));
                };
                let mut players = Vec::new();
                if self.card_art_on().await {
                    for name in names.iter().filter_map(Value::as_str).take(MAX_NAMES) {
                        let art = self.card_art.of(name.trim()).await.map_err(failed)?;
                        if !art.is_empty() {
                            players.push(json!({"name": name.trim(), "art": art}));
                        }
                    }
                }
                Ok(Value::Array(players))
            }
            "adminCardArt" => {
                self.require_staff(caller, 1).await?;
                let name = p.first().and_then(Value::as_str).unwrap_or("").trim();
                self.card_art.listed(name).await.map(Value::Array).map_err(failed)
            }
            "adminCardArtRemove" => {
                let actor = self.require_staff(caller, 1).await?;
                let account = text(p, 0, "userName").map_err(failed)?;
                let card = text(p, 1, "card").map_err(failed)?;
                let reason = p.get(2).and_then(Value::as_str).unwrap_or("").trim();
                if reason.is_empty() {
                    return Err(Outcome::error(INVALID_PARAMS, "Say why; it goes in the audit log"));
                }
                let removed = self.card_art.remove(account.trim(), &card, keep).await.map_err(failed)?;
                if removed && keep {
                    self.record_audit(&actor, "cardart.remove", Some(account.trim()), Some(card.trim()), Some(reason))
                        .await;
                }
                Ok(Value::Bool(removed))
            }
            _ => Err(Outcome::error(METHOD_NOT_FOUND, "Not a card art method")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::ServerConfig;
    use std::sync::Arc;

    /// a JPEG's headers, as far as the check reads, with `fill` to tell pictures apart
    fn jpeg(width: u16, height: u16, fill: u8) -> Vec<u8> {
        let mut b = vec![0xff, 0xd8, 0xff, 0xe0, 0x00, 0x04, 0x00, 0x00, 0xff, 0xc0, 0x00, 0x11, 0x08];
        b.extend(height.to_be_bytes());
        b.extend(width.to_be_bytes());
        b.extend([fill; 40]);
        b
    }

    fn webp(chunk: &[u8; 4], body: &[u8]) -> Vec<u8> {
        let mut b = b"RIFF\0\0\0\0WEBP".to_vec();
        b.extend(chunk);
        b.extend([0; 4]);
        b.extend(body);
        b.resize(60, 0);
        b
    }

    fn encode(bytes: &[u8]) -> String {
        crate::session::base64_encode(bytes)
    }

    async fn server() -> Arc<SessionManager> {
        let config = ServerConfig { accounts: true, owner: "Olga".into(), ..Default::default() };
        let sessions = SessionManager::in_memory(config).await.unwrap();
        for (connection, name) in (1..).zip(["Alice", "Bob", "Olga"]) {
            let caller = Caller { ip: "127.0.0.1".into(), connection, ..Default::default() };
            let params = vec![json!("s"), json!(name), json!("password123"), json!(format!("{name}@example.test"))];
            assert_eq!(
                sessions.call(&caller, &request("authRegister", params)).await,
                Outcome::Result(json!(true)),
                "{name}"
            );
        }
        sessions
    }

    fn request(method: &str, params: Vec<Value>) -> Request {
        Request { id: Some(json!(1)), method: method.into(), params }
    }

    async fn call(server: &SessionManager, user: &str, method: &str, params: Value) -> Result<Value, String> {
        let caller = Caller { user: Some(user.into()), account: true, ..Default::default() };
        let request = request(method, params.as_array().unwrap().clone());
        match server.card_art_call(&caller, &request, true).await {
            Outcome::Result(value) => Ok(value),
            other => Err(format!("{other:?}")),
        }
    }

    #[test]
    fn only_still_pictures_of_a_card_like_size() {
        assert_eq!(check_picture(&jpeg(745, 1040, 0)), Ok("image/jpeg"));
        assert!(check_picture(&jpeg(20000, 20000, 0)).unwrap_err().contains("20000"));
        assert!(check_picture(&jpeg(10, 1040, 0)).is_err());
        // 745 × 1040 in each of WebP's three forms
        assert_eq!(check_picture(&webp(b"VP8 ", &[0, 0, 0, 0x9d, 1, 0x2a, 0xe9, 2, 0x10, 4])), Ok("image/webp"));
        let bits = 744u32 | 1039 << 14;
        let [a, b, c, d] = bits.to_le_bytes();
        assert_eq!(check_picture(&webp(b"VP8L", &[0x2f, a, b, c, d])), Ok("image/webp"));
        assert_eq!(check_picture(&webp(b"VP8X", &[0, 0, 0, 0, 0xe8, 2, 0, 0x0f, 4, 0])), Ok("image/webp"));
        assert!(check_picture(&webp(b"VP8X", &[2, 0, 0, 0, 0xe8, 2, 0, 0x0f, 4, 0])).is_err(), "animated");
        assert!(check_picture(b"<svg xmlns='http://www.w3.org/2000/svg' onload='alert(1)'></svg>").is_err());
        assert!(check_picture(b"\xff\xd8\xff").is_err());
        assert!(check_picture(b"").is_err());
        assert!(check_picture(&vec![0; MAX_BYTES + 1]).unwrap_err().contains("too large"));
    }

    #[tokio::test]
    async fn a_player_uploads_and_the_table_sees_it() {
        let server = server().await;
        let picture = jpeg(745, 1040, 1);
        let kept = call(&server, "alice", "cardArtUpload", json!(["Sol Ring", encode(&picture), true])).await.unwrap();
        let id = kept["picture"].as_str().unwrap().to_string();
        assert_eq!(server.card_art.picture(&id).await, Some(("image/jpeg".into(), picture)));
        assert_eq!(server.card_art.picture("../../etc/passwd").await, None);

        let seen = call(&server, "Bob", "cardArtOf", json!([["ALICE", "Bob"]])).await.unwrap();
        assert_eq!(seen.as_array().unwrap().len(), 1, "players without art are left out");
        assert_eq!(seen[0]["name"], "ALICE");
        assert_eq!(seen[0]["art"][0]["card"], "Sol Ring");
        assert_eq!(seen[0]["art"][0]["fullCard"], true);

        // a second picture takes the first one's place, whose bytes go
        let next = encode(&jpeg(745, 1040, 2));
        call(&server, "Alice", "cardArtUpload", json!(["Sol Ring", next, false])).await.unwrap();
        assert_eq!(server.card_art.picture(&id).await, None);
        // Bob can't take Alice's down, only his own
        assert_eq!(call(&server, "Bob", "cardArtRemove", json!(["Sol Ring"])).await, Ok(json!(false)));
        assert_eq!(call(&server, "Alice", "cardArtRemove", json!(["Sol Ring"])).await, Ok(json!(true)));
        assert_eq!(call(&server, "Bob", "cardArtOf", json!([["Alice"]])).await, Ok(json!([])));
    }

    #[tokio::test]
    async fn a_shared_picture_stays_until_nobody_uses_it() {
        let server = server().await;
        let data = encode(&jpeg(745, 1040, 3));
        let id = sha256_hex(&jpeg(745, 1040, 3));
        call(&server, "Alice", "cardArtUpload", json!(["Island", data, false])).await.unwrap();
        call(&server, "Bob", "cardArtUpload", json!(["Forest", data, false])).await.unwrap();
        server.card_art.remove_all("alice").await;
        assert!(server.card_art.picture(&id).await.is_some());
        server.card_art.remove_all("Bob").await;
        assert!(server.card_art.picture(&id).await.is_none());
    }

    #[tokio::test]
    async fn staff_remove_art_and_turn_it_off() {
        let server = server().await;
        let data = encode(&jpeg(745, 1040, 4));
        call(&server, "Alice", "cardArtUpload", json!(["Sol Ring", data, false])).await.unwrap();
        assert!(call(&server, "Bob", "adminCardArt", json!([])).await.is_err());
        assert!(call(&server, "Bob", "adminCardArtRemove", json!(["Alice", "Sol Ring", "x"])).await.is_err());
        let listed = call(&server, "Olga", "adminCardArt", json!([])).await.unwrap();
        assert_eq!(listed[0]["account"], "Alice");
        assert!(call(&server, "Olga", "adminCardArtRemove", json!(["Alice", "Sol Ring", " "])).await.is_err());
        assert_eq!(
            call(&server, "Olga", "adminCardArtRemove", json!(["alice", "Sol Ring", "not nice"])).await,
            Ok(json!(true))
        );
        assert_eq!(call(&server, "Olga", "adminCardArt", json!(["Alice"])).await, Ok(json!([])));

        call(&server, "Alice", "cardArtUpload", json!(["Sol Ring", data, false])).await.unwrap();
        let caller = Caller { user: Some("Olga".into()), account: true, ..Default::default() };
        let off = request("adminSetSetting", vec![json!(SETTING), json!("off"), json!("test")]);
        assert!(matches!(server.call(&caller, &off).await, Outcome::Result(_)));
        assert!(!server.card_art_on().await);
        assert_eq!(server.setting_value("runtime.cardArt").await.as_deref(), Some("off"), "Java reads this one");
        assert!(call(&server, "Alice", "cardArtUpload", json!(["Mox Opal", data, false])).await.is_err());
        assert_eq!(call(&server, "Bob", "cardArtOf", json!([["Alice"]])).await, Ok(json!([])));
    }

    #[tokio::test]
    async fn shadow_changes_nothing() {
        let server = server().await;
        let caller = Caller { user: Some("Alice".into()), account: true, ..Default::default() };
        let params = vec![json!("Sol Ring"), json!(encode(&jpeg(745, 1040, 5))), json!(false)];
        let request = request("cardArtUpload", params);
        assert!(matches!(server.card_art_call(&caller, &request, false).await, Outcome::Result(_)));
        assert_eq!(call(&server, "Alice", "cardArtOf", json!([["Alice"]])).await, Ok(json!([])));
    }
}
