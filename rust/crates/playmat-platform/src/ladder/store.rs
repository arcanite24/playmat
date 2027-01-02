//! SQLite persistence (`db/ladder.db`) with safe idempotent migrations covering:
//! `ladder_rating`, `ladder_standing`, `ladder_games`, `ladder_picks`, `ladder_rewards`,
//! `ladder_ghosts`, `ladder_bot_telemetry`, `ladder_prefs`, `league_formats`, and `league_decks`.

use crate::ladder::ratings::Rating;
use crate::ladder::seasons::MYTHIC_STEP;
use serde::{Deserialize, Serialize};
use sqlx::sqlite::SqlitePool;
use sqlx::Row;
use std::collections::HashSet;

pub const LIFETIME_SEASON: i64 = -1;

const BASE_TABLES: &[&str] = &[
    "CREATE TABLE IF NOT EXISTS `ladder_rating` (\
     `subject` TEXT NOT NULL, `format` TEXT NOT NULL, `queue` TEXT NOT NULL, \
     `rating` REAL NOT NULL, `rd` REAL NOT NULL, `volatility` REAL NOT NULL, \
     `games` INTEGER NOT NULL, `updated` INTEGER NOT NULL, \
     PRIMARY KEY (`subject`, `format`, `queue`))",
    "CREATE TABLE IF NOT EXISTS `ladder_standing` (\
     `user` TEXT NOT NULL, `format` TEXT NOT NULL, `queue` TEXT NOT NULL, \
     `season` INTEGER NOT NULL, `step` INTEGER NOT NULL, `peak` INTEGER NOT NULL, \
     `streak` INTEGER NOT NULL, `won` INTEGER NOT NULL, `lost` INTEGER NOT NULL, \
     `drew` INTEGER NOT NULL, `updated` INTEGER NOT NULL, \
     PRIMARY KEY (`user`, `format`, `queue`, `season`))",
    "CREATE TABLE IF NOT EXISTS `ladder_games` (\
     `id` TEXT PRIMARY KEY, `table_id` TEXT, `user` TEXT NOT NULL, `format` TEXT NOT NULL, \
     `queue` TEXT NOT NULL, `season` INTEGER NOT NULL, `bot` TEXT NOT NULL, `deck` TEXT, \
     `status` TEXT NOT NULL, `started` INTEGER NOT NULL, `ended` INTEGER, \
     `step_before` INTEGER, `step_after` INTEGER, `rating_before` REAL, `rating_after` REAL, \
     `engine` TEXT, `bot_deck` TEXT, `bot_deck_variant` TEXT, `bot_archetype` TEXT, \
     `turns` INTEGER, `game_score` TEXT, `pod_bots` TEXT, `opponent_kind` TEXT DEFAULT 'pilot', \
     `opponent_name` TEXT, `ghost_owner` TEXT, `placement` INTEGER, `pilot_json` TEXT)",
    "CREATE TABLE IF NOT EXISTS `ladder_picks` (\
     `user` TEXT NOT NULL, `format` TEXT NOT NULL, `queue` TEXT NOT NULL, \
     `bot_id` TEXT NOT NULL, `picked_at` INTEGER NOT NULL, \
     PRIMARY KEY (`user`, `format`, `queue`))",
    "CREATE TABLE IF NOT EXISTS `ladder_rewards` (\
     `user` TEXT NOT NULL, `format` TEXT NOT NULL, `queue` TEXT NOT NULL, \
     `season` INTEGER NOT NULL, `rank` TEXT NOT NULL, `paid` INTEGER NOT NULL, \
     PRIMARY KEY (`user`, `format`, `queue`, `season`, `rank`))",
    "CREATE TABLE IF NOT EXISTS `ladder_ghosts` (\
     `id` TEXT PRIMARY KEY, `owner` TEXT NOT NULL, `format` TEXT NOT NULL, \
     `deck_name` TEXT NOT NULL, `archetype` TEXT NOT NULL, `colors` TEXT NOT NULL, \
     `deck_json` TEXT NOT NULL, `rating` REAL NOT NULL DEFAULT 1200.0, \
     `avatar` TEXT, `sleeve` TEXT, `playmat` TEXT, `frame` TEXT, `title` TEXT, \
     `wins` INTEGER NOT NULL DEFAULT 0, `losses` INTEGER NOT NULL DEFAULT 0, \
     `created_at` INTEGER NOT NULL, `updated_at` INTEGER NOT NULL)",
    "CREATE TABLE IF NOT EXISTS `ladder_bot_telemetry` (\
     `bot_id` TEXT NOT NULL, `format` TEXT NOT NULL, `queue` TEXT NOT NULL, \
     `wins` INTEGER NOT NULL DEFAULT 0, `losses` INTEGER NOT NULL DEFAULT 0, \
     `draws` INTEGER NOT NULL DEFAULT 0, `rating_sum` REAL NOT NULL DEFAULT 0.0, \
     `updated_at` INTEGER NOT NULL, \
     PRIMARY KEY (`bot_id`, `format`, `queue`))",
    "CREATE TABLE IF NOT EXISTS `ladder_prefs` (\
     `user` TEXT NOT NULL COLLATE NOCASE PRIMARY KEY, \
     `prefer_humans` INTEGER NOT NULL DEFAULT 1, \
     `fast_pacing` INTEGER NOT NULL DEFAULT 0, \
     `share_ranked_ghosts` INTEGER NOT NULL DEFAULT 0, \
     `updated_at` INTEGER NOT NULL DEFAULT 0)",
    "CREATE TABLE IF NOT EXISTS `league_formats` (\
     `user` VARCHAR COLLATE NOCASE, `format` VARCHAR, `started` INTEGER DEFAULT 1, \
     `packs` INTEGER DEFAULT 6, `startedAt` BIGINT, PRIMARY KEY(`user`, `format`))",
    "CREATE TABLE IF NOT EXISTS `league_decks` (\
     `id` VARCHAR PRIMARY KEY, `user` VARCHAR COLLATE NOCASE, `format` VARCHAR, \
     `name` VARCHAR, `deck` TEXT, `updatedAt` BIGINT)",
];

const LADDER_GAMES_COLUMNS: &[(&str, &str)] = &[
    ("table_id", "TEXT"),
    ("bot", "TEXT NOT NULL DEFAULT ''"),
    ("deck", "TEXT"),
    ("step_before", "INTEGER"),
    ("step_after", "INTEGER"),
    ("rating_before", "REAL"),
    ("rating_after", "REAL"),
    ("engine", "TEXT"),
    ("bot_deck", "TEXT"),
    ("bot_deck_variant", "TEXT"),
    ("bot_archetype", "TEXT"),
    ("turns", "INTEGER"),
    ("game_score", "TEXT"),
    ("pod_bots", "TEXT"),
    ("opponent_kind", "TEXT DEFAULT 'pilot'"),
    ("opponent_name", "TEXT"),
    ("ghost_owner", "TEXT"),
    ("placement", "INTEGER"),
    ("pilot_json", "TEXT"),
];

const INDEXES: &[&str] = &[
    "CREATE INDEX IF NOT EXISTS `ladder_games_by_user` ON `ladder_games` (`user`, `started`)",
    "CREATE INDEX IF NOT EXISTS `ladder_games_by_status` ON `ladder_games` (`status`)",
    "CREATE INDEX IF NOT EXISTS `ladder_games_by_season` ON `ladder_games` (`format`, `queue`, `season`)",
    "CREATE INDEX IF NOT EXISTS `ladder_games_by_table` ON `ladder_games` (`table_id`)",
    "CREATE INDEX IF NOT EXISTS `ladder_standing_by_season` ON `ladder_standing` (`format`, `queue`, `season`)",
    "CREATE INDEX IF NOT EXISTS `ladder_ghosts_by_format` ON `ladder_ghosts` (`format`, `rating`)",
    "CREATE INDEX IF NOT EXISTS `ladder_ghosts_by_owner` ON `ladder_ghosts` (`owner`, `format`)",
];

/// Runs idempotent table creation, column migrations, and legacy stub data migration.
pub async fn migrate(pool: &SqlitePool) -> anyhow::Result<()> {
    for sql in BASE_TABLES {
        sqlx::query(sql).execute(pool).await?;
    }
    ensure_columns(pool, "ladder_games", LADDER_GAMES_COLUMNS).await?;
    for sql in INDEXES {
        sqlx::query(sql).execute(pool).await?;
    }
    migrate_legacy_rust_stub(pool).await;
    Ok(())
}

async fn ensure_columns(pool: &SqlitePool, table: &str, columns: &[(&str, &str)]) -> anyhow::Result<()> {
    let rows = sqlx::query(&format!("PRAGMA table_info(`{table}`)")).fetch_all(pool).await?;
    let existing: HashSet<String> =
        rows.into_iter().filter_map(|r| r.try_get::<String, _>(1).ok()).map(|s| s.to_ascii_lowercase()).collect();
    for (col, decl) in columns {
        if !existing.contains(&col.to_ascii_lowercase()) {
            sqlx::query(&format!("ALTER TABLE `{table}` ADD COLUMN `{col}` {decl}")).execute(pool).await?;
        }
    }
    Ok(())
}

/// Migrates any rows from the old Stage 3C stub table `ladder_standings` into `ladder_standing` + `ladder_rating`.
async fn migrate_legacy_rust_stub(pool: &SqlitePool) {
    let has_legacy: Option<i64> =
        sqlx::query_scalar("SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'ladder_standings'")
            .fetch_optional(pool)
            .await
            .ok()
            .flatten();
    if has_legacy.is_none() {
        return;
    }
    let rows = sqlx::query(
        "SELECT `user`, `queue`, `format`, `season`, `step`, `peakStep`, `streak`, `won`, `lost`, `drew`, \
         `rating`, `rd`, `vol`, `updatedAt` FROM `ladder_standings`",
    )
    .fetch_all(pool)
    .await
    .unwrap_or_default();
    for r in rows {
        let user: String = r.try_get(0).unwrap_or_default();
        let ukey = user.to_lowercase();
        let queue: String = r.try_get(1).unwrap_or_else(|_| "open".into());
        let format: String = r.try_get(2).unwrap_or_else(|_| "standard".into());
        let season: i64 = r.try_get(3).unwrap_or(0);
        let step: i64 = r.try_get(4).unwrap_or(0);
        let peak: i64 = r.try_get(5).unwrap_or(0);
        let streak: i64 = r.try_get(6).unwrap_or(0);
        let won: i64 = r.try_get(7).unwrap_or(0);
        let lost: i64 = r.try_get(8).unwrap_or(0);
        let drew: i64 = r.try_get(9).unwrap_or(0);
        let rating: f64 = r.try_get(10).unwrap_or(1200.0);
        let rd: f64 = r.try_get(11).unwrap_or(200.0);
        let vol: f64 = r.try_get(12).unwrap_or(0.06);
        let updated: i64 = r.try_get(13).unwrap_or(0);
        let _ = sqlx::query(
            "INSERT OR IGNORE INTO `ladder_standing` \
             (`user`, `format`, `queue`, `season`, `step`, `peak`, `streak`, `won`, `lost`, `drew`, `updated`) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&ukey)
        .bind(&format)
        .bind(&queue)
        .bind(season)
        .bind(step)
        .bind(peak)
        .bind(streak)
        .bind(won)
        .bind(lost)
        .bind(drew)
        .bind(updated)
        .execute(pool)
        .await;
        let _ = sqlx::query(
            "INSERT OR IGNORE INTO `ladder_rating` \
             (`subject`, `format`, `queue`, `rating`, `rd`, `volatility`, `games`, `updated`) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(user_subject(&ukey))
        .bind(&format)
        .bind(&queue)
        .bind(rating)
        .bind(rd)
        .bind(vol)
        .bind(won + lost + drew)
        .bind(updated)
        .execute(pool)
        .await;
    }
}

pub fn user_key(user: &str) -> String {
    user.trim().to_lowercase()
}

pub fn user_subject(user: &str) -> String {
    format!("user:{}", user_key(user))
}

#[derive(Debug, Clone)]
pub struct RatingRow {
    pub rating: Rating,
    pub games: i64,
    pub updated: i64,
}

#[derive(Debug, Clone)]
pub struct StandingRow {
    pub user: String,
    pub format: String,
    pub queue: String,
    pub season: i64,
    pub step: i64,
    pub peak: i64,
    pub streak: i64,
    pub won: i64,
    pub lost: i64,
    pub drew: i64,
    pub updated: i64,
}

impl StandingRow {
    pub fn empty(user: &str, format: &str, queue: &str, season: i64, now: i64) -> Self {
        Self {
            user: user_key(user),
            format: format.to_string(),
            queue: queue.to_string(),
            season,
            step: 0,
            peak: 0,
            streak: 0,
            won: 0,
            lost: 0,
            drew: 0,
            updated: now,
        }
    }
}

#[derive(Debug, Clone)]
pub struct GameRow {
    pub id: String,
    pub table_id: String,
    pub user: String,
    pub format: String,
    pub queue: String,
    pub season: i64,
    pub bot: String,
    pub deck: String,
    pub status: String,
    pub started: i64,
    pub ended: Option<i64>,
    pub step_before: Option<i64>,
    pub step_after: Option<i64>,
    pub rating_before: Option<f64>,
    pub rating_after: Option<f64>,
    pub engine: Option<String>,
    pub bot_deck: Option<String>,
    pub bot_deck_variant: Option<String>,
    pub bot_archetype: Option<String>,
    pub turns: Option<i64>,
    pub game_score: Option<String>,
    pub pod_bots: Option<String>,
    pub opponent_kind: String,
    pub opponent_name: Option<String>,
    pub ghost_owner: Option<String>,
    pub placement: Option<i64>,
    pub pilot_json: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LadderPrefs {
    pub prefer_humans: bool,
    pub fast_pacing: bool,
    pub share_ranked_ghosts: bool,
}

impl Default for LadderPrefs {
    fn default() -> Self {
        Self { prefer_humans: true, fast_pacing: false, share_ranked_ghosts: false }
    }
}

#[derive(Debug, Clone)]
pub struct GhostRow {
    pub id: String,
    pub owner: String,
    pub format: String,
    pub deck_name: String,
    pub archetype: String,
    pub colors: String,
    pub deck_json: String,
    pub rating: f64,
    pub avatar: Option<String>,
    pub sleeve: Option<String>,
    pub playmat: Option<String>,
    pub frame: Option<String>,
    pub title: Option<String>,
    pub wins: i64,
    pub losses: i64,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone)]
pub struct BoardRow {
    pub user: String,
    pub value: i64,
    pub games: i64,
    pub at: i64,
}

#[derive(Clone)]
pub struct LadderStore {
    pool: SqlitePool,
}

impl LadderStore {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }

    pub fn pool(&self) -> &SqlitePool {
        &self.pool
    }

    // ---- Ratings

    pub async fn rating(&self, subject: &str, format: &str, queue: &str) -> Option<RatingRow> {
        let row = sqlx::query(
            "SELECT `rating`, `rd`, `volatility`, `games`, `updated` \
             FROM `ladder_rating` WHERE `subject` = ? AND `format` = ? AND `queue` = ?",
        )
        .bind(subject)
        .bind(format)
        .bind(queue)
        .fetch_optional(&self.pool)
        .await
        .ok()
        .flatten()?;
        Some(RatingRow {
            rating: Rating::new(
                row.try_get::<f64, _>(0).unwrap_or(1200.0),
                row.try_get::<f64, _>(1).unwrap_or(350.0),
                row.try_get::<f64, _>(2).unwrap_or(0.06),
            ),
            games: row.try_get::<i64, _>(3).unwrap_or(0),
            updated: row.try_get::<i64, _>(4).unwrap_or(0),
        })
    }

    pub async fn put_rating(&self, subject: &str, format: &str, queue: &str, r: Rating, games: i64, now: i64) {
        let _ = sqlx::query(
            "INSERT INTO `ladder_rating` (`subject`, `format`, `queue`, `rating`, `rd`, `volatility`, `games`, `updated`) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?) \
             ON CONFLICT (`subject`, `format`, `queue`) DO UPDATE SET \
             `rating` = excluded.`rating`, `rd` = excluded.`rd`, `volatility` = excluded.`volatility`, \
             `games` = excluded.`games`, `updated` = excluded.`updated`",
        )
        .bind(subject)
        .bind(format)
        .bind(queue)
        .bind(r.rating)
        .bind(r.rd)
        .bind(r.volatility)
        .bind(games)
        .bind(now)
        .execute(&self.pool)
        .await;
    }

    /// Logs human-vs-bot outcomes in `ladder_bot_telemetry` instead of mutating live bot ratings.
    #[allow(clippy::too_many_arguments)]
    pub async fn record_bot_telemetry(
        &self,
        bot_id: &str,
        format: &str,
        queue: &str,
        bot_won: bool,
        draw: bool,
        human_rating: f64,
        now: i64,
    ) {
        let w = i64::from(bot_won && !draw);
        let l = i64::from(!bot_won && !draw);
        let d = i64::from(draw);
        let _ = sqlx::query(
            "INSERT INTO `ladder_bot_telemetry` (`bot_id`, `format`, `queue`, `wins`, `losses`, `draws`, `rating_sum`, `updated_at`) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?) \
             ON CONFLICT (`bot_id`, `format`, `queue`) DO UPDATE SET \
             `wins` = `wins` + excluded.`wins`, `losses` = `losses` + excluded.`losses`, \
             `draws` = `draws` + excluded.`draws`, `rating_sum` = `rating_sum` + excluded.`rating_sum`, \
             `updated_at` = excluded.`updated_at`",
        )
        .bind(bot_id)
        .bind(format)
        .bind(queue)
        .bind(w)
        .bind(l)
        .bind(d)
        .bind(human_rating)
        .bind(now)
        .execute(&self.pool)
        .await;
    }

    // ---- Standings

    pub async fn max_season(&self) -> i64 {
        let max_s: Option<i64> = sqlx::query_scalar(
            "SELECT MAX(m) FROM (SELECT MAX(`season`) AS m FROM `ladder_standing` \
             UNION ALL SELECT MAX(`season`) AS m FROM `ladder_games`)",
        )
        .fetch_optional(&self.pool)
        .await
        .ok()
        .flatten()
        .flatten();
        max_s.unwrap_or(-1)
    }

    pub async fn standing(&self, user: &str, format: &str, queue: &str, season: i64) -> Option<StandingRow> {
        let ukey = user_key(user);
        let row = sqlx::query(
            "SELECT `step`, `peak`, `streak`, `won`, `lost`, `drew`, `updated` \
             FROM `ladder_standing` WHERE `user` = ? AND `format` = ? AND `queue` = ? AND `season` = ?",
        )
        .bind(&ukey)
        .bind(format)
        .bind(queue)
        .bind(season)
        .fetch_optional(&self.pool)
        .await
        .ok()
        .flatten()?;
        Some(StandingRow {
            user: ukey,
            format: format.to_string(),
            queue: queue.to_string(),
            season,
            step: row.try_get(0).unwrap_or(0),
            peak: row.try_get(1).unwrap_or(0),
            streak: row.try_get(2).unwrap_or(0),
            won: row.try_get(3).unwrap_or(0),
            lost: row.try_get(4).unwrap_or(0),
            drew: row.try_get(5).unwrap_or(0),
            updated: row.try_get(6).unwrap_or(0),
        })
    }

    pub async fn standings(&self, user: &str, format: &str, queue: &str) -> Vec<StandingRow> {
        let ukey = user_key(user);
        let rows = sqlx::query(
            "SELECT `season`, `step`, `peak`, `streak`, `won`, `lost`, `drew`, `updated` \
             FROM `ladder_standing` WHERE `user` = ? AND `format` = ? AND `queue` = ? ORDER BY `season` DESC",
        )
        .bind(&ukey)
        .bind(format)
        .bind(queue)
        .fetch_all(&self.pool)
        .await
        .unwrap_or_default();
        rows.into_iter()
            .map(|r| StandingRow {
                user: ukey.clone(),
                format: format.to_string(),
                queue: queue.to_string(),
                season: r.try_get(0).unwrap_or(0),
                step: r.try_get(1).unwrap_or(0),
                peak: r.try_get(2).unwrap_or(0),
                streak: r.try_get(3).unwrap_or(0),
                won: r.try_get(4).unwrap_or(0),
                lost: r.try_get(5).unwrap_or(0),
                drew: r.try_get(6).unwrap_or(0),
                updated: r.try_get(7).unwrap_or(0),
            })
            .collect()
    }

    pub async fn standing_before(&self, user: &str, format: &str, queue: &str, season: i64) -> Option<StandingRow> {
        self.standings(user, format, queue).await.into_iter().find(|s| s.season < season)
    }

    pub async fn put_standing(&self, s: &StandingRow) {
        let _ = sqlx::query(
            "INSERT INTO `ladder_standing` \
             (`user`, `format`, `queue`, `season`, `step`, `peak`, `streak`, `won`, `lost`, `drew`, `updated`) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?) \
             ON CONFLICT (`user`, `format`, `queue`, `season`) DO UPDATE SET \
             `step` = excluded.`step`, `peak` = excluded.`peak`, `streak` = excluded.`streak`, \
             `won` = excluded.`won`, `lost` = excluded.`lost`, `drew` = excluded.`drew`, `updated` = excluded.`updated`",
        )
        .bind(user_key(&s.user))
        .bind(&s.format)
        .bind(&s.queue)
        .bind(s.season)
        .bind(s.step)
        .bind(s.peak)
        .bind(s.streak)
        .bind(s.won)
        .bind(s.lost)
        .bind(s.drew)
        .bind(s.updated)
        .execute(&self.pool)
        .await;
    }

    // ---- Games

    pub async fn start_game(&self, g: &GameRow) {
        let _ = sqlx::query(
            "INSERT OR REPLACE INTO `ladder_games` \
             (`id`, `table_id`, `user`, `format`, `queue`, `season`, `bot`, `deck`, `status`, `started`, `ended`, \
              `step_before`, `step_after`, `rating_before`, `rating_after`, `engine`, `bot_deck`, `bot_deck_variant`, \
              `bot_archetype`, `turns`, `game_score`, `pod_bots`, `opponent_kind`, `opponent_name`, `ghost_owner`, \
              `placement`, `pilot_json`) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&g.id)
        .bind(&g.table_id)
        .bind(user_key(&g.user))
        .bind(&g.format)
        .bind(&g.queue)
        .bind(g.season)
        .bind(&g.bot)
        .bind(&g.deck)
        .bind(&g.status)
        .bind(g.started)
        .bind(g.ended)
        .bind(g.step_before)
        .bind(g.step_after)
        .bind(g.rating_before)
        .bind(g.rating_after)
        .bind(&g.engine)
        .bind(&g.bot_deck)
        .bind(&g.bot_deck_variant)
        .bind(&g.bot_archetype)
        .bind(g.turns)
        .bind(&g.game_score)
        .bind(&g.pod_bots)
        .bind(&g.opponent_kind)
        .bind(&g.opponent_name)
        .bind(&g.ghost_owner)
        .bind(g.placement)
        .bind(&g.pilot_json)
        .execute(&self.pool)
        .await;
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn end_game(
        &self,
        id: &str,
        status: &str,
        ended: i64,
        step_before: Option<i64>,
        step_after: Option<i64>,
        rating_before: Option<f64>,
        rating_after: Option<f64>,
        turns: Option<i64>,
        game_score: Option<&str>,
        placement: Option<i64>,
    ) -> bool {
        sqlx::query(
            "UPDATE `ladder_games` SET `status` = ?, `ended` = ?, `step_before` = ?, `step_after` = ?, \
             `rating_before` = ?, `rating_after` = ?, `turns` = COALESCE(?, `turns`), \
             `game_score` = COALESCE(?, `game_score`), `placement` = COALESCE(?, `placement`) \
             WHERE `id` = ? AND `status` = 'playing'",
        )
        .bind(status)
        .bind(ended)
        .bind(step_before)
        .bind(step_after)
        .bind(rating_before)
        .bind(rating_after)
        .bind(turns)
        .bind(game_score)
        .bind(placement)
        .bind(id)
        .execute(&self.pool)
        .await
        .map(|r| r.rows_affected() == 1)
        .unwrap_or(false)
    }

    pub async fn void_game(&self, id: &str, ended: i64) {
        let _ = sqlx::query(
            "UPDATE `ladder_games` SET `status` = 'void', `ended` = ? WHERE `id` = ? AND `status` = 'playing'",
        )
        .bind(ended)
        .bind(id)
        .execute(&self.pool)
        .await;
    }

    pub async fn playing_games_for_table(&self, table_id: &str, game_id: &str) -> Vec<GameRow> {
        let sql = format!(
            "SELECT {} FROM `ladder_games` WHERE (`table_id` = ? OR `id` = ?) AND `status` = 'playing'",
            GAME_COLS
        );
        sqlx::query(&sql)
            .bind(table_id)
            .bind(game_id)
            .fetch_all(&self.pool)
            .await
            .unwrap_or_default()
            .into_iter()
            .map(row_to_game)
            .collect()
    }

    pub async fn active_playing_for_user(&self, user: &str) -> Option<GameRow> {
        let sql = format!(
            "SELECT {} FROM `ladder_games` WHERE `user` = ? AND `status` = 'playing' ORDER BY `started` DESC LIMIT 1",
            GAME_COLS
        );
        sqlx::query(&sql).bind(user_key(user)).fetch_optional(&self.pool).await.ok().flatten().map(row_to_game)
    }

    pub async fn game_for_user(&self, id_or_table: &str, user: &str) -> Option<GameRow> {
        let sql = format!(
            "SELECT {} FROM `ladder_games` WHERE (`id` = ? OR `table_id` = ?) AND `user` = ? ORDER BY `started` DESC LIMIT 1",
            GAME_COLS
        );
        sqlx::query(&sql)
            .bind(id_or_table)
            .bind(id_or_table)
            .bind(user_key(user))
            .fetch_optional(&self.pool)
            .await
            .ok()
            .flatten()
            .map(row_to_game)
    }

    pub async fn games_recent(&self, user: &str, format: &str, queue: &str, limit: i64) -> Vec<GameRow> {
        let sql = format!(
            "SELECT {} FROM `ladder_games` WHERE `user` = ? AND `format` = ? AND `queue` = ? \
             AND `status` != 'void' ORDER BY `started` DESC LIMIT ?",
            GAME_COLS
        );
        sqlx::query(&sql)
            .bind(user_key(user))
            .bind(format)
            .bind(queue)
            .bind(limit)
            .fetch_all(&self.pool)
            .await
            .unwrap_or_default()
            .into_iter()
            .map(row_to_game)
            .collect()
    }

    pub async fn finished_games(&self, user: &str, format: &str, queue: &str, limit: i64) -> Vec<GameRow> {
        let sql = format!(
            "SELECT {} FROM `ladder_games` WHERE `user` = ? AND `format` = ? AND `queue` = ? \
             AND `status` IN ('won', 'lost', 'drew') ORDER BY `started` DESC LIMIT ?",
            GAME_COLS
        );
        sqlx::query(&sql)
            .bind(user_key(user))
            .bind(format)
            .bind(queue)
            .bind(limit)
            .fetch_all(&self.pool)
            .await
            .unwrap_or_default()
            .into_iter()
            .map(row_to_game)
            .collect()
    }

    pub async fn season_games(&self, user: &str, format: &str, queue: &str, season: i64) -> Vec<GameRow> {
        let sql = format!(
            "SELECT {} FROM `ladder_games` WHERE `user` = ? AND `format` = ? AND `queue` = ? AND `season` = ? \
             AND `status` IN ('won', 'lost', 'drew') ORDER BY `started` DESC",
            GAME_COLS
        );
        sqlx::query(&sql)
            .bind(user_key(user))
            .bind(format)
            .bind(queue)
            .bind(season)
            .fetch_all(&self.pool)
            .await
            .unwrap_or_default()
            .into_iter()
            .map(row_to_game)
            .collect()
    }

    // ---- Rewards

    pub async fn pay_reward(&self, user: &str, format: &str, queue: &str, season: i64, rank: &str, now: i64) -> bool {
        sqlx::query(
            "INSERT OR IGNORE INTO `ladder_rewards` (`user`, `format`, `queue`, `season`, `rank`, `paid`) \
             VALUES (?, ?, ?, ?, ?, ?)",
        )
        .bind(user_key(user))
        .bind(format)
        .bind(queue)
        .bind(season)
        .bind(rank)
        .bind(now)
        .execute(&self.pool)
        .await
        .map(|r| r.rows_affected() == 1)
        .unwrap_or(false)
    }

    pub async fn has_reward(&self, user: &str, format: &str, queue: &str, season: i64, rank: &str) -> bool {
        sqlx::query_scalar::<_, i64>(
            "SELECT 1 FROM `ladder_rewards` WHERE `user` = ? AND `format` = ? AND `queue` = ? AND `season` = ? AND `rank` = ?",
        )
        .bind(user_key(user))
        .bind(format)
        .bind(queue)
        .bind(season)
        .bind(rank)
        .fetch_optional(&self.pool)
        .await
        .ok()
        .flatten()
        .is_some()
    }

    // ---- Prefs

    pub async fn prefs(&self, user: &str) -> LadderPrefs {
        let row = sqlx::query(
            "SELECT `prefer_humans`, `fast_pacing`, `share_ranked_ghosts` FROM `ladder_prefs` WHERE `user` = ?",
        )
        .bind(user_key(user))
        .fetch_optional(&self.pool)
        .await
        .ok()
        .flatten();
        match row {
            Some(r) => LadderPrefs {
                prefer_humans: r.try_get::<i64, _>(0).unwrap_or(1) != 0,
                fast_pacing: r.try_get::<i64, _>(1).unwrap_or(0) != 0,
                share_ranked_ghosts: r.try_get::<i64, _>(2).unwrap_or(0) != 0,
            },
            None => LadderPrefs::default(),
        }
    }

    pub async fn put_prefs(&self, user: &str, prefs: LadderPrefs, now: i64) {
        let _ = sqlx::query(
            "INSERT INTO `ladder_prefs` (`user`, `prefer_humans`, `fast_pacing`, `share_ranked_ghosts`, `updated_at`) \
             VALUES (?, ?, ?, ?, ?) \
             ON CONFLICT (`user`) DO UPDATE SET \
             `prefer_humans` = excluded.`prefer_humans`, `fast_pacing` = excluded.`fast_pacing`, \
             `share_ranked_ghosts` = excluded.`share_ranked_ghosts`, `updated_at` = excluded.`updated_at`",
        )
        .bind(user_key(user))
        .bind(i64::from(prefs.prefer_humans))
        .bind(i64::from(prefs.fast_pacing))
        .bind(i64::from(prefs.share_ranked_ghosts))
        .bind(now)
        .execute(&self.pool)
        .await;
    }

    // ---- Ghosts

    pub async fn upsert_ghost(&self, ghost: &GhostRow, max_per_user_format: usize) {
        let owner_key = user_key(&ghost.owner);
        // If same owner + format + deck_name exists, update it in place
        let existing: Option<String> = sqlx::query_scalar(
            "SELECT `id` FROM `ladder_ghosts` WHERE LOWER(`owner`) = ? AND `format` = ? AND LOWER(`deck_name`) = LOWER(?) LIMIT 1",
        )
        .bind(&owner_key)
        .bind(&ghost.format)
        .bind(&ghost.deck_name)
        .fetch_optional(&self.pool)
        .await
        .ok()
        .flatten();

        if let Some(existing_id) = existing {
            let _ = sqlx::query(
                "UPDATE `ladder_ghosts` SET `archetype` = ?, `colors` = ?, `deck_json` = ?, `rating` = ?, \
                 `avatar` = ?, `sleeve` = ?, `playmat` = ?, `frame` = ?, `title` = ?, `updated_at` = ? WHERE `id` = ?",
            )
            .bind(&ghost.archetype)
            .bind(&ghost.colors)
            .bind(&ghost.deck_json)
            .bind(ghost.rating)
            .bind(&ghost.avatar)
            .bind(&ghost.sleeve)
            .bind(&ghost.playmat)
            .bind(&ghost.frame)
            .bind(&ghost.title)
            .bind(ghost.updated_at)
            .bind(&existing_id)
            .execute(&self.pool)
            .await;
            return;
        }

        let _ = sqlx::query(
            "INSERT INTO `ladder_ghosts` \
             (`id`, `owner`, `format`, `deck_name`, `archetype`, `colors`, `deck_json`, `rating`, \
              `avatar`, `sleeve`, `playmat`, `frame`, `title`, `wins`, `losses`, `created_at`, `updated_at`) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 0, 0, ?, ?)",
        )
        .bind(&ghost.id)
        .bind(&ghost.owner)
        .bind(&ghost.format)
        .bind(&ghost.deck_name)
        .bind(&ghost.archetype)
        .bind(&ghost.colors)
        .bind(&ghost.deck_json)
        .bind(ghost.rating)
        .bind(&ghost.avatar)
        .bind(&ghost.sleeve)
        .bind(&ghost.playmat)
        .bind(&ghost.frame)
        .bind(&ghost.title)
        .bind(ghost.created_at)
        .bind(ghost.updated_at)
        .execute(&self.pool)
        .await;

        // Enforce cap of max_per_user_format (3) by evicting oldest rows
        let ids: Vec<String> = sqlx::query_scalar(
            "SELECT `id` FROM `ladder_ghosts` WHERE LOWER(`owner`) = ? AND `format` = ? ORDER BY `updated_at` DESC",
        )
        .bind(&owner_key)
        .bind(&ghost.format)
        .fetch_all(&self.pool)
        .await
        .unwrap_or_default();
        for old_id in ids.into_iter().skip(max_per_user_format) {
            let _ = sqlx::query("DELETE FROM `ladder_ghosts` WHERE `id` = ?").bind(&old_id).execute(&self.pool).await;
        }
    }

    pub async fn ghosts_for_format(&self, format: &str, exclude_owner: &str) -> Vec<GhostRow> {
        let rows = sqlx::query(
            "SELECT `id`, `owner`, `format`, `deck_name`, `archetype`, `colors`, `deck_json`, `rating`, \
             `avatar`, `sleeve`, `playmat`, `frame`, `title`, `wins`, `losses`, `created_at`, `updated_at` \
             FROM `ladder_ghosts` WHERE `format` = ? AND LOWER(`owner`) != ?",
        )
        .bind(format)
        .bind(user_key(exclude_owner))
        .fetch_all(&self.pool)
        .await
        .unwrap_or_default();
        rows.into_iter().map(row_to_ghost).collect()
    }

    pub async fn ghost_by_id(&self, id: &str) -> Option<GhostRow> {
        sqlx::query(
            "SELECT `id`, `owner`, `format`, `deck_name`, `archetype`, `colors`, `deck_json`, `rating`, \
             `avatar`, `sleeve`, `playmat`, `frame`, `title`, `wins`, `losses`, `created_at`, `updated_at` \
             FROM `ladder_ghosts` WHERE `id` = ?",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .ok()
        .flatten()
        .map(row_to_ghost)
    }

    pub async fn record_ghost_result(&self, id: &str, ghost_won: bool, now: i64) {
        let sql = if ghost_won {
            "UPDATE `ladder_ghosts` SET `wins` = `wins` + 1, `updated_at` = ? WHERE `id` = ?"
        } else {
            "UPDATE `ladder_ghosts` SET `losses` = `losses` + 1, `updated_at` = ? WHERE `id` = ?"
        };
        let _ = sqlx::query(sql).bind(now).bind(id).execute(&self.pool).await;
    }

    // ---- Mythic Board

    pub async fn mythic_humans(&self, format: &str, queue: &str, season: i64) -> Vec<BoardRow> {
        let rows = sqlx::query(
            "SELECT s.`user`, \
             COALESCE( \
               (SELECT ROUND(g.`rating_after`) FROM `ladder_games` g \
                WHERE g.`user` = s.`user` AND g.`format` = s.`format` AND g.`queue` = s.`queue` \
                AND g.`season` = s.`season` AND g.`rating_after` IS NOT NULL \
                AND g.`status` IN ('won', 'lost', 'drew') ORDER BY g.`ended` DESC LIMIT 1), \
               (SELECT ROUND(r.`rating`) FROM `ladder_rating` r \
                WHERE r.`subject` = 'user:' || s.`user` AND r.`format` = s.`format` AND r.`queue` = s.`queue`), \
               1500 \
             ) AS rating, \
             s.`won` + s.`lost` + s.`drew` AS games, s.`updated` \
             FROM `ladder_standing` s \
             WHERE s.`format` = ? AND s.`queue` = ? AND s.`season` = ? \
             AND s.`peak` >= ? AND (s.`won` + s.`lost` + s.`drew`) > 0 \
             ORDER BY rating DESC LIMIT 50",
        )
        .bind(format)
        .bind(queue)
        .bind(season)
        .bind(MYTHIC_STEP)
        .fetch_all(&self.pool)
        .await
        .unwrap_or_default();
        rows.into_iter()
            .map(|r| BoardRow {
                user: r.try_get::<String, _>(0).unwrap_or_default(),
                value: r
                    .try_get::<f64, _>(1)
                    .map(|v| v.round() as i64)
                    .or_else(|_| r.try_get::<i64, _>(1))
                    .unwrap_or(1500),
                games: r.try_get::<i64, _>(2).unwrap_or(0),
                at: r.try_get::<i64, _>(3).unwrap_or(0),
            })
            .collect()
    }
}

const GAME_COLS: &str = "`id`, `table_id`, `user`, `format`, `queue`, `season`, `bot`, `deck`, `status`, \
    `started`, `ended`, `step_before`, `step_after`, `rating_before`, `rating_after`, `engine`, \
    `bot_deck`, `bot_deck_variant`, `bot_archetype`, `turns`, `game_score`, `pod_bots`, \
    `opponent_kind`, `opponent_name`, `ghost_owner`, `placement`, `pilot_json`";

fn row_to_game(r: sqlx::sqlite::SqliteRow) -> GameRow {
    GameRow {
        id: r.try_get(0).unwrap_or_default(),
        table_id: r.try_get::<Option<String>, _>(1).ok().flatten().unwrap_or_default(),
        user: r.try_get(2).unwrap_or_default(),
        format: r.try_get(3).unwrap_or_default(),
        queue: r.try_get(4).unwrap_or_default(),
        season: r.try_get(5).unwrap_or(0),
        bot: r.try_get(6).unwrap_or_default(),
        deck: r.try_get::<Option<String>, _>(7).ok().flatten().unwrap_or_default(),
        status: r.try_get(8).unwrap_or_default(),
        started: r.try_get(9).unwrap_or(0),
        ended: r.try_get(10).ok().flatten(),
        step_before: r.try_get(11).ok().flatten(),
        step_after: r.try_get(12).ok().flatten(),
        rating_before: r.try_get(13).ok().flatten(),
        rating_after: r.try_get(14).ok().flatten(),
        engine: r.try_get(15).ok().flatten(),
        bot_deck: r.try_get(16).ok().flatten(),
        bot_deck_variant: r.try_get(17).ok().flatten(),
        bot_archetype: r.try_get(18).ok().flatten(),
        turns: r.try_get(19).ok().flatten(),
        game_score: r.try_get(20).ok().flatten(),
        pod_bots: r.try_get(21).ok().flatten(),
        opponent_kind: r.try_get::<Option<String>, _>(22).ok().flatten().unwrap_or_else(|| "pilot".into()),
        opponent_name: r.try_get(23).ok().flatten(),
        ghost_owner: r.try_get(24).ok().flatten(),
        placement: r.try_get(25).ok().flatten(),
        pilot_json: r.try_get(26).ok().flatten(),
    }
}

fn row_to_ghost(r: sqlx::sqlite::SqliteRow) -> GhostRow {
    GhostRow {
        id: r.try_get(0).unwrap_or_default(),
        owner: r.try_get(1).unwrap_or_default(),
        format: r.try_get(2).unwrap_or_default(),
        deck_name: r.try_get(3).unwrap_or_default(),
        archetype: r.try_get(4).unwrap_or_default(),
        colors: r.try_get(5).unwrap_or_default(),
        deck_json: r.try_get(6).unwrap_or_default(),
        rating: r.try_get(7).unwrap_or(1200.0),
        avatar: r.try_get(8).ok().flatten(),
        sleeve: r.try_get(9).ok().flatten(),
        playmat: r.try_get(10).ok().flatten(),
        frame: r.try_get(11).ok().flatten(),
        title: r.try_get(12).ok().flatten(),
        wins: r.try_get(13).unwrap_or(0),
        losses: r.try_get(14).unwrap_or(0),
        created_at: r.try_get(15).unwrap_or(0),
        updated_at: r.try_get(16).unwrap_or(0),
    }
}
