//! Split one-time lifetime cosmetics (`season = -1`) from recurring per-season climb and
//! season-end rewards across Open, Bo3, Pod, and League, plus real Seasonal Contract payouts.

use crate::ladder::roster::LeagueConfig;
use crate::ladder::seasons::{rank_index, tiers_gained, RANKS};
use crate::ladder::store::{user_key, LadderStore, LIFETIME_SEASON};
use serde_json::{json, Value};
use sqlx::sqlite::SqlitePool;
use std::collections::HashMap;

pub const SEASON_END_KEY: &str = "season-end";

#[derive(Debug, Clone, Default)]
pub struct PaidRewards {
    pub cosmetics: Vec<Value>,
    pub coins: i64,
    pub xp: i64,
    pub tokens: i64,
    pub packs: i64,
    pub wildcards: HashMap<String, i64>,
    pub contracts_completed: Vec<String>,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct SeasonEndPayout {
    pub coins: i64,
    pub tokens: i64,
    pub packs: i64,
    pub mythic_wildcards: i64,
}

#[derive(Debug, Clone, Copy)]
pub struct ContractSpec {
    pub id: &'static str,
    pub target: i64,
    pub coins: i64,
    pub xp: i64,
    pub tokens: i64,
}

pub const CONTRACTS: &[ContractSpec] = &[
    ContractSpec { id: "versatile", target: 3, coins: 75, xp: 100, tokens: 0 },
    ContractSpec { id: "field-tested", target: 5, coins: 100, xp: 150, tokens: 0 },
    ContractSpec { id: "streak-master", target: 5, coins: 100, xp: 0, tokens: 1 },
    ContractSpec { id: "rival-avenged", target: 1, coins: 50, xp: 75, tokens: 0 },
    ContractSpec { id: "bo3-comeback", target: 1, coins: 100, xp: 0, tokens: 1 },
];

pub fn contract_spec(id: &str) -> Option<ContractSpec> {
    CONTRACTS.iter().copied().find(|c| c.id == id)
}

/// Recurring per-season rank climb reward for Open / Bo3 / Pod (paid every season!).
pub fn seasonal_rank_reward(rank: &str) -> (i64, i64, i64) {
    // (coins, capsule_tokens, pack_tokens)
    match rank {
        "bronze" => (25, 0, 0),
        "silver" => (100, 0, 0),
        "gold" => (150, 1, 0),
        "platinum" => (200, 0, 1),
        "diamond" => (300, 1, 1),
        "mythic" => (500, 2, 2),
        _ => (0, 0, 0),
    }
}

/// Season-end reward preview / payout for Open, Bo3, Pod, or League based on peak step.
pub fn season_end_payout(queue: &str, peak_step: i64, league_cfg: &LeagueConfig) -> SeasonEndPayout {
    let rank = RANKS[rank_index(peak_step)];
    if queue == "league" {
        if let Some(se) = league_cfg.season_end.get(rank) {
            return SeasonEndPayout { coins: 0, tokens: 0, packs: se.packs, mythic_wildcards: se.mythic };
        }
        return match rank {
            "bronze" => SeasonEndPayout { coins: 0, tokens: 0, packs: 1, mythic_wildcards: 0 },
            "silver" => SeasonEndPayout { coins: 0, tokens: 0, packs: 2, mythic_wildcards: 0 },
            "gold" => SeasonEndPayout { coins: 0, tokens: 0, packs: 3, mythic_wildcards: 0 },
            "platinum" => SeasonEndPayout { coins: 0, tokens: 0, packs: 4, mythic_wildcards: 0 },
            "diamond" => SeasonEndPayout { coins: 0, tokens: 0, packs: 5, mythic_wildcards: 0 },
            "mythic" => SeasonEndPayout { coins: 0, tokens: 0, packs: 6, mythic_wildcards: 2 },
            _ => SeasonEndPayout::default(),
        };
    }
    // Recurring Season 2+ Open / Bo3 / Pod season-end rewards
    match rank {
        "bronze" => SeasonEndPayout { coins: 75, tokens: 0, packs: 0, mythic_wildcards: 0 },
        "silver" => SeasonEndPayout { coins: 150, tokens: 0, packs: 1, mythic_wildcards: 0 },
        "gold" => SeasonEndPayout { coins: 250, tokens: 1, packs: 1, mythic_wildcards: 0 },
        "platinum" => SeasonEndPayout { coins: 350, tokens: 1, packs: 2, mythic_wildcards: 0 },
        "diamond" => SeasonEndPayout { coins: 500, tokens: 2, packs: 2, mythic_wildcards: 0 },
        "mythic" => SeasonEndPayout { coins: 750, tokens: 3, packs: 3, mythic_wildcards: 1 },
        _ => SeasonEndPayout::default(),
    }
}

/// Lifetime cosmetics unlocked once per account when first reaching a rank in any Ranked queue.
fn lifetime_cosmetics_for_rank(rank: &str) -> Vec<(&'static str, String)> {
    match rank {
        "bronze" => vec![("frame", "frame-bronze".into())],
        "silver" => vec![("frame", "frame-silver".into()), ("title", "ranked-silver".into())],
        "gold" => {
            vec![("frame", "frame-gold".into()), ("sleeve", "ranked-gold".into()), ("title", "ranked-gold".into())]
        }
        "platinum" => vec![("frame", "frame-storm".into()), ("title", "ranked-platinum".into())],
        "diamond" => vec![
            ("frame", "frame-rune".into()),
            ("sleeve", "ranked-diamond".into()),
            ("title", "ranked-diamond".into()),
        ],
        "mythic" => {
            vec![("frame", "frame-crown".into()), ("sleeve", "ranked-mythic".into()), ("title", "ranked-mythic".into())]
        }
        _ => Vec::new(),
    }
}

/// Pays rank-up rewards for Open / Bo3 / Pod:
/// - One-time lifetime cosmetics (`season = -1`, shared across queues for the account)
/// - Recurring per-season climb coins, capsule tokens, and pack tokens (`season = current_season`)
#[allow(clippy::too_many_arguments)]
pub async fn pay_ranked_climb(
    store: &LadderStore,
    career_pool: Option<&SqlitePool>,
    user: &str,
    format: &str,
    queue: &str,
    season: i64,
    reached_ranks: &[String],
    now: i64,
) -> PaidRewards {
    let mut paid = PaidRewards::default();
    let ukey = user_key(user);

    for rank in reached_ranks {
        // 1. One-time lifetime cosmetics (season = -1, queue = "open" shared lifetime key)
        if store.pay_reward(&ukey, format, "open", LIFETIME_SEASON, rank, now).await {
            for (kind, id) in lifetime_cosmetics_for_rank(rank) {
                if let Some(cpool) = career_pool {
                    let _ = ensure_career_profile(cpool, &ukey, now).await;
                    let _ = sqlx::query(
                        "CREATE TABLE IF NOT EXISTS `unlocks` (`user` TEXT NOT NULL, `kind` TEXT NOT NULL, `item` TEXT NOT NULL, `at` INTEGER NOT NULL, PRIMARY KEY (`user`, `kind`, `item`))",
                    )
                    .execute(cpool)
                    .await;
                    let inserted = sqlx::query(
                        "INSERT OR IGNORE INTO `unlocks` (`user`, `kind`, `item`, `at`) VALUES (?, ?, ?, ?)",
                    )
                    .bind(&ukey)
                    .bind(kind)
                    .bind(&id)
                    .bind(now)
                    .execute(cpool)
                    .await
                    .map(|r| r.rows_affected() == 1)
                    .unwrap_or(false);
                    if inserted {
                        paid.cosmetics.push(json!({"kind": kind, "id": id}));
                    }
                } else {
                    paid.cosmetics.push(json!({"kind": kind, "id": id}));
                }
            }
        }

        // 2. Recurring per-season climb rewards (paid once per user, format, queue, season, rank)
        if store.pay_reward(&ukey, format, queue, season, rank, now).await {
            let (coins, tokens, packs) = seasonal_rank_reward(rank);
            paid.coins += coins;
            paid.tokens += tokens;
            paid.packs += packs;
        }
    }

    if paid.coins > 0 || paid.tokens > 0 || paid.packs > 0 {
        if let Some(pool) = career_pool {
            credit_career_profile(pool, &ukey, paid.coins, 0, paid.tokens, paid.packs, &HashMap::new(), now).await;
        }
    }
    paid
}

/// Pays League climb rewards: tier packs, rank wildcards, and uncommon wildcard every 5 wins.
#[allow(clippy::too_many_arguments)]
pub async fn pay_league_climb(
    store: &LadderStore,
    career_pool: Option<&SqlitePool>,
    user: &str,
    format: &str,
    season: i64,
    first_game: bool,
    peak_before: i64,
    peak_after: i64,
    reached_ranks: &[String],
    total_wins: i64,
    won_this_game: bool,
    now: i64,
) -> PaidRewards {
    let mut paid = PaidRewards::default();
    let ukey = user_key(user);

    for t in tiers_gained(peak_before, peak_after, first_game) {
        if store.pay_reward(&ukey, format, "league", season, &format!("tier-{t}"), now).await {
            paid.packs += 1;
        }
    }
    for rank in reached_ranks {
        if store.pay_reward(&ukey, format, "league", season, rank, now).await {
            let wc = match rank.as_str() {
                "gold" | "mythic" => "mythic",
                "silver" | "platinum" | "diamond" => "rare",
                _ => "uncommon",
            };
            *paid.wildcards.entry(wc.to_string()).or_default() += 1;
            let (coins, tokens, _) = seasonal_rank_reward(rank);
            paid.coins += coins / 2;
            paid.tokens += tokens;
        }
    }
    if won_this_game && total_wins > 0 && total_wins % 5 == 0 {
        *paid.wildcards.entry("uncommon".to_string()).or_default() += 1;
    }

    if paid.packs > 0 {
        let _ =
            sqlx::query("UPDATE `league_formats` SET `packs` = `packs` + ? WHERE LOWER(`user`) = ? AND `format` = ?")
                .bind(paid.packs)
                .bind(&ukey)
                .bind(format)
                .execute(store.pool())
                .await;
    }

    if let Some(cpool) = career_pool {
        credit_career_profile(cpool, &ukey, paid.coins, 0, paid.tokens, 0, &paid.wildcards, now).await;
    }
    paid
}

/// Pays season-end rewards once per `(user, format, queue, last_season)` when rolling into a new season.
#[allow(clippy::too_many_arguments)]
pub async fn pay_season_end(
    store: &LadderStore,
    career_pool: Option<&SqlitePool>,
    league_cfg: &LeagueConfig,
    user: &str,
    format: &str,
    queue: &str,
    last_season: i64,
    last_peak: i64,
    now: i64,
) -> Option<SeasonEndPayout> {
    let ukey = user_key(user);
    if !store.pay_reward(&ukey, format, queue, last_season, SEASON_END_KEY, now).await {
        return None;
    }
    let payout = season_end_payout(queue, last_peak, league_cfg);
    if queue == "league" && payout.packs > 0 {
        let _ =
            sqlx::query("UPDATE `league_formats` SET `packs` = `packs` + ? WHERE LOWER(`user`) = ? AND `format` = ?")
                .bind(payout.packs)
                .bind(&ukey)
                .bind(format)
                .execute(store.pool())
                .await;
    }
    if let Some(cpool) = career_pool {
        let mut wcs = HashMap::new();
        if payout.mythic_wildcards > 0 {
            wcs.insert("mythic".to_string(), payout.mythic_wildcards);
        }
        let career_packs = if queue == "league" { 0 } else { payout.packs };
        credit_career_profile(cpool, &ukey, payout.coins, 0, payout.tokens, career_packs, &wcs, now).await;
    }
    Some(payout)
}

/// Evaluates and pays any newly completed Seasonal Contracts for `(user, format, queue, season)`.
#[allow(clippy::too_many_arguments)]
pub async fn pay_completed_contracts(
    store: &LadderStore,
    career_pool: Option<&SqlitePool>,
    user: &str,
    format: &str,
    queue: &str,
    season: i64,
    progress_by_id: &HashMap<&'static str, i64>,
    now: i64,
) -> PaidRewards {
    let mut paid = PaidRewards::default();
    let ukey = user_key(user);
    for spec in CONTRACTS {
        if spec.id == "bo3-comeback" && queue != "bo3" {
            continue;
        }
        let prog = progress_by_id.get(spec.id).copied().unwrap_or(0);
        if prog < spec.target {
            continue;
        }
        let key = format!("contract:{}", spec.id);
        if store.pay_reward(&ukey, format, queue, season, &key, now).await {
            paid.coins += spec.coins;
            paid.xp += spec.xp;
            paid.tokens += spec.tokens;
            paid.contracts_completed.push(spec.id.to_string());
        }
    }
    if paid.coins > 0 || paid.xp > 0 || paid.tokens > 0 {
        if let Some(pool) = career_pool {
            credit_career_profile(pool, &ukey, paid.coins, paid.xp, paid.tokens, 0, &HashMap::new(), now).await;
        }
    }
    paid
}

async fn ensure_career_profile(cpool: &SqlitePool, ukey: &str, now: i64) -> Result<(), sqlx::Error> {
    sqlx::query("INSERT OR IGNORE INTO `profile` (`user`, `created`, `starter`, `coins`) VALUES (?, ?, '', 0)")
        .bind(ukey)
        .bind(now)
        .execute(cpool)
        .await?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
async fn credit_career_profile(
    cpool: &SqlitePool,
    ukey: &str,
    coins: i64,
    xp: i64,
    tokens: i64,
    packs: i64,
    wildcards: &HashMap<String, i64>,
    now: i64,
) {
    let _ = ensure_career_profile(cpool, ukey, now).await;
    let wc_c = wildcards.get("common").copied().unwrap_or(0);
    let wc_u = wildcards.get("uncommon").copied().unwrap_or(0);
    let wc_r = wildcards.get("rare").copied().unwrap_or(0);
    let wc_m = wildcards.get("mythic").copied().unwrap_or(0);
    let _ = sqlx::query(
        "UPDATE `profile` SET \
         `coins` = `coins` + ?, `xp` = `xp` + ?, `capsule_tokens` = `capsule_tokens` + ?, \
         `pack_tokens` = `pack_tokens` + ?, `wc_common` = `wc_common` + ?, \
         `wc_uncommon` = `wc_uncommon` + ?, `wc_rare` = `wc_rare` + ?, `wc_mythic` = `wc_mythic` + ? \
         WHERE `user` = ?",
    )
    .bind(coins)
    .bind(xp)
    .bind(tokens)
    .bind(packs)
    .bind(wc_c)
    .bind(wc_u)
    .bind(wc_r)
    .bind(wc_m)
    .bind(ukey)
    .execute(cpool)
    .await;
}
