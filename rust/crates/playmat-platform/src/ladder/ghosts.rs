//! Opt-in Community Ghost decks (`ladder_ghosts`):
//! - Default opt-in `false` via `ladderPrefsSet({ shareRankedGhosts: true })`
//! - On Ranked/League win with a legal deck, snapshots up to 3 ghosts per `(user, format)`
//! - Never self-matches (`owner != challenger`)
//! - On ghost defense win, credits passive coins to the ghost owner (with daily cap) and writes a Solo inbox notice

use crate::ladder::roster::{color_playmat, color_sleeve, infer_archetype_from_text, Persona};
use crate::ladder::seasons::frame_for_rating;
use crate::ladder::store::{user_key, GhostRow, LadderStore};
use crate::session::{now_ms, SessionManager};
use crate::solo::SoloManager;
use serde_json::{json, Value};
use sqlx::sqlite::{SqliteConnectOptions, SqlitePool, SqlitePoolOptions};
use std::path::Path;
use std::time::Duration;

pub const MAX_GHOSTS_PER_USER_FORMAT: usize = 3;
pub const GHOST_DEFENSE_COINS: i64 = 15;
pub const GHOST_MAX_DEFENSE_REWARDS_PER_DAY: i64 = 5;

/// Captures a winning human deck as a Community Ghost if the player opted in (`shareRankedGhosts == true`)
/// and the deck passes basic format size legality.
#[allow(clippy::too_many_arguments)]
pub async fn maybe_capture_ghost(
    store: &LadderStore,
    sessions: &SessionManager,
    user: &str,
    format: &str,
    deck: &Value,
    deck_name: &str,
    rating: f64,
    now: i64,
) -> bool {
    let prefs = store.prefs(user).await;
    if !prefs.share_ranked_ghosts {
        return false;
    }
    if !is_ghost_capture_legal(format, deck) {
        return false;
    }

    let (archetype, colors) = infer_deck_archetype_and_colors(deck, deck_name);
    let udata = sessions.user_data_of(user);
    let str_opt =
        |k: &str| udata.get(k).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);

    let ghost = GhostRow {
        id: format!("ghost-{}", uuid::Uuid::new_v4()),
        owner: user.to_string(),
        format: format.to_string(),
        deck_name: if deck_name.trim().is_empty() { "Community Deck".into() } else { deck_name.trim().to_string() },
        archetype,
        colors: if colors.is_empty() { "C".into() } else { colors },
        deck_json: deck.to_string(),
        rating,
        avatar: str_opt("avatar").or_else(|| Some("wolf".into())),
        sleeve: str_opt("sleeve"),
        playmat: str_opt("playmat"),
        frame: str_opt("frame"),
        title: str_opt("title"),
        wins: 0,
        losses: 0,
        created_at: now,
        updated_at: now,
    };
    store.upsert_ghost(&ghost, MAX_GHOSTS_PER_USER_FORMAT).await;
    true
}

/// Checks minimal deck legality before capturing a community ghost.
pub fn is_ghost_capture_legal(format: &str, deck: &Value) -> bool {
    let main_count = sum_zone_cards(deck, "cards");
    let cmdr_count = sum_zone_cards(deck, "commanders");
    let sb_count = sum_zone_cards(deck, "sideboard");
    match format {
        "commander" => (main_count + cmdr_count) >= 98 && (cmdr_count >= 1 || sb_count >= 1),
        "brawl" => (main_count + cmdr_count) >= 58 && (cmdr_count >= 1 || sb_count >= 1),
        _ => main_count >= 60 && sb_count <= 15,
    }
}

fn sum_zone_cards(deck: &Value, field: &str) -> usize {
    let Some(arr) = deck.get(field).and_then(Value::as_array) else {
        return 0;
    };
    arr.iter()
        .map(|item| {
            if item.is_string() {
                1usize
            } else {
                item.get("amount").or_else(|| item.get("quantity")).and_then(Value::as_u64).unwrap_or(1) as usize
            }
        })
        .sum()
}

/// Infers macro archetype and WUBRG colors from a deck's card names and deck title.
pub fn infer_deck_archetype_and_colors(deck: &Value, deck_name: &str) -> (String, String) {
    let mut text = deck_name.to_lowercase();
    let mut w = false;
    let mut u = false;
    let mut b = false;
    let mut r = false;
    let mut g = false;
    let mut burn_hits = 0usize;
    let mut counter_hits = 0usize;
    let mut ramp_hits = 0usize;
    let mut gy_hits = 0usize;

    for zone in ["cards", "commanders", "sideboard"] {
        let Some(arr) = deck.get(zone).and_then(Value::as_array) else { continue };
        for item in arr {
            let name = item
                .as_str()
                .or_else(|| item.get("cardName").or_else(|| item.get("name")).and_then(Value::as_str))
                .unwrap_or("");
            let low = name.to_lowercase();
            text.push(' ');
            text.push_str(&low);
            if low.contains("plains") || low.contains("swords to plowshares") || low.contains("path to exile") {
                w = true;
            }
            if low.contains("island") || low.contains("counterspell") || low.contains("opt") || low.contains("consider")
            {
                u = true;
            }
            if low.contains("swamp")
                || low.contains("thoughtseize")
                || low.contains("fatal push")
                || low.contains("doom blade")
            {
                b = true;
            }
            if low.contains("mountain")
                || low.contains("lightning bolt")
                || low.contains("shock")
                || low.contains("monastery swiftspear")
            {
                r = true;
            }
            if low.contains("forest") || low.contains("llanowar elves") || low.contains("rampant growth") {
                g = true;
            }
            if low.contains("bolt") || low.contains("lava spike") || low.contains("skewer") || low.contains("shock") {
                burn_hits += 1;
            }
            if low.contains("counterspell") || low.contains("negate") || low.contains("wrath") || low.contains("absorb")
            {
                counter_hits += 1;
            }
            if low.contains("llanowar")
                || low.contains("cultivate")
                || low.contains("rampant growth")
                || low.contains("sol ring")
            {
                ramp_hits += 1;
            }
            if low.contains("reanimate") || low.contains("unearth") || low.contains("exhume") || low.contains("dredge")
            {
                gy_hits += 1;
            }
        }
    }

    let mut colors = String::new();
    if w {
        colors.push('W');
    }
    if u {
        colors.push('U');
    }
    if b {
        colors.push('B');
    }
    if r {
        colors.push('R');
    }
    if g {
        colors.push('G');
    }

    let archetype = if gy_hits >= 2 {
        "graveyard".into()
    } else if counter_hits >= 2 {
        "control".into()
    } else if burn_hits >= 3 {
        "burn".into()
    } else if ramp_hits >= 2 {
        "ramp".into()
    } else {
        infer_archetype_from_text(&text)
    };
    (archetype, colors)
}

pub fn ghost_persona(ghost: &GhostRow) -> Persona {
    Persona {
        name: format!("{}'s Ghost", ghost.owner),
        avatar: ghost.avatar.clone().or_else(|| Some("wolf".into())),
        sleeve: ghost.sleeve.clone().or_else(|| Some(color_sleeve(&ghost.colors).into())),
        playmat: ghost.playmat.clone().or_else(|| Some(color_playmat(&ghost.colors).into())),
        frame: ghost.frame.clone().or_else(|| Some(frame_for_rating(ghost.rating).into())),
        title: ghost.title.clone().or_else(|| Some("ghost-challenger".into())),
    }
}

pub fn ghost_opponent_view(ghost: &GhostRow) -> Value {
    let p = ghost_persona(ghost);
    json!({
        "botId": ghost.id,
        "name": p.name,
        "avatar": p.avatar,
        "sleeve": p.sleeve,
        "playmat": p.playmat,
        "frame": p.frame,
        "title": p.title,
        "deckName": ghost.deck_name,
        "colors": ghost.colors,
        "search": "half",
        "archetype": ghost.archetype,
        "tier": "ghost",
        "tagline": format!("Community Ghost by {}", ghost.owner),
        "keyCards": [],
        "deckHidden": false,
        "opponentKind": "ghost",
        "ghostOwner": ghost.owner,
    })
}

/// Credits passive coins and writes a Solo inbox notice when a player's ghost defends a match.
#[allow(clippy::too_many_arguments)]
pub async fn record_ghost_defense(
    store: &LadderStore,
    solo: &SoloManager,
    solo_db_path: Option<&Path>,
    career_pool: Option<&SqlitePool>,
    ghost_id: &str,
    challenger: &str,
    ghost_won: bool,
    now: i64,
) -> bool {
    store.record_ghost_result(ghost_id, ghost_won, now).await;
    if !ghost_won {
        return false;
    }
    let Some(ghost) = store.ghost_by_id(ghost_id).await else {
        return false;
    };
    let owner = ghost.owner.clone();
    let owner_key = user_key(&owner);

    // Daily cap check via ladder_rewards using day key
    let (day, _) = crate::career::utc_day_and_week(now);
    let mut credited = false;
    for slot in 0..GHOST_MAX_DEFENSE_REWARDS_PER_DAY {
        let key = format!("ghost-defense:{day}:{slot}");
        if store.pay_reward(&owner_key, &ghost.format, "ghost", 0, &key, now).await {
            credited = true;
            break;
        }
    }

    if credited {
        if let Some(cpool) = career_pool {
            let _ = sqlx::query(
                "INSERT OR IGNORE INTO `profile` (`user`, `created`, `starter`, `coins`) VALUES (?, ?, '', 0)",
            )
            .bind(&owner_key)
            .bind(now)
            .execute(cpool)
            .await;
            let _ = sqlx::query("UPDATE `profile` SET `coins` = `coins` + ? WHERE `user` = ?")
                .bind(GHOST_DEFENSE_COINS)
                .bind(&owner_key)
                .execute(cpool)
                .await;
        }
    }

    let title = format!("Your {} ghost defended!", ghost.deck_name);
    let body = if credited {
        format!(
            "Your {} ({}) ghost defeated {} in Ranked and earned +{} coins.",
            ghost.deck_name, ghost.format, challenger, GHOST_DEFENSE_COINS
        )
    } else {
        format!("Your {} ({}) ghost defeated {} in Ranked.", ghost.deck_name, ghost.format, challenger)
    };

    // Persist in solo_state (works in-memory and on-disk)
    let notice_json = json!({
        "kind": "ghost_defense",
        "title": title,
        "body": body,
        "coins": if credited { GHOST_DEFENSE_COINS } else { 0 },
        "at": now_ms(),
    })
    .to_string();
    solo.set_state(&owner, "ghost.lastDefense", &notice_json).await;

    // Also insert directly into solo_inbox when backed by db/solo.db
    if let Some(path) = solo_db_path {
        if let Ok(pool) = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(SqliteConnectOptions::new().filename(path).busy_timeout(Duration::from_secs(5)))
            .await
        {
            let _ = sqlx::query(
                "INSERT INTO `solo_inbox` (`user`, `kind`, `title`, `body`, `seen`, `createdAt`) \
                 VALUES (?, 'ghost_defense', ?, ?, 0, ?)",
            )
            .bind(&owner)
            .bind(&title)
            .bind(&body)
            .bind(now)
            .execute(&pool)
            .await;
        }
    }
    credited
}
