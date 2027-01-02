//! Overhauled `RankedMatchmaker` implementing all 4 deck diversity layers:
//! 1. Wide rating window (`MIN_DISTINCT_DECKS = 14`, `RATING_SIGMA = 135.0`), 20-game freshness (`W_FRESH = 2.5`),
//!    10-game archetype anti-monoculture histogram weighting, `family` shell cooldowns,
//!    universal Bronze/Silver bracket protection across ALL formats, Bo3 0-SB exclusion,
//!    and full 3-seat deduplication for Commander Pods.
//! 2. Decoupled pilot persona rotation + deterministic flex-slot deck mutation (`roster.rs`).
//! 3. Opt-in Community Ghost mixing (20% chance when eligible non-self ghosts exist).
//! 4. Bronze-Gold Procedural FNM Brew decks (`tier = "brew"`).

use crate::ladder::ghosts::{ghost_opponent_view, ghost_persona};
use crate::ladder::roster::{BotEntry, LadderRoster, Persona};
use crate::ladder::seasons::{effective_target, rank_index, rank_profile};
use crate::ladder::store::{GameRow, GhostRow};
use serde_json::Value;
use std::collections::{HashMap, HashSet};

pub const MIN_DISTINCT_DECKS: usize = 14;
pub const RATING_SIGMA: f64 = 135.0;
pub const FRESH_WINDOW: usize = 20;
pub const ARCHETYPE_WINDOW: usize = 10;
pub const W_FRESH: f64 = 2.5;
pub const LOSS_DECK_COOLDOWN: usize = 4;
pub const RECENT_DECK_COOLDOWN: usize = 3;
pub const FAMILY_COOLDOWN: usize = 3;
pub const BELOW_WINDOW: f64 = 110.0;
pub const ABOVE_WINDOW: f64 = 65.0;
pub const WINDOW_WIDEN: f64 = 55.0;
/// Target share of matches drawn from eligible Community Ghosts (20%, inside 15-25% band).
pub const GHOST_MIX_PROB: f64 = 0.20;

#[derive(Debug, Clone)]
pub struct MatchPick {
    pub bot_id: String,
    pub opponent_kind: String, // "pilot" | "ghost"
    pub ghost_owner: Option<String>,
    pub bot: Option<BotEntry>,
    pub ghost: Option<GhostRow>,
    pub persona: Persona,
    pub deck: Value,
    pub base_deck: Value,
    pub deck_ref: String,
    pub deck_name: String,
    pub deck_variant: Option<String>,
    pub archetype: String,
    pub colors: String,
    pub family: String,
    pub rating: f64,
    pub rd: f64,
    pub skill: i64,
    pub ai_pin: Option<String>,
    pub ai_playbook: Option<String>,
}

impl MatchPick {
    pub fn opponent_view(&self) -> Value {
        if let Some(ghost) = &self.ghost {
            return ghost_opponent_view(ghost);
        }
        if let Some(bot) = &self.bot {
            return LadderRoster::opponent_view(bot, &self.persona, &self.opponent_kind, self.ghost_owner.as_deref());
        }
        serde_json::json!({
            "botId": self.bot_id,
            "name": self.persona.name,
            "deckName": self.deck_name,
            "colors": self.colors,
            "archetype": self.archetype,
            "opponentKind": self.opponent_kind,
            "deckHidden": false,
        })
    }

    pub fn user_data(&self) -> Value {
        LadderRoster::bot_user_data_with_skill(&self.persona, &self.colors, self.rating, self.skill)
    }
}

/// Fast deterministic SplitMix64 PRNG for seeded opponent selection and Monte Carlo testing.
#[derive(Debug, Clone)]
pub struct MatchRng(u64);

impl MatchRng {
    pub fn new(seed: u64) -> Self {
        Self(if seed == 0 { 0x9e37_79b9_7f4a_7c15 } else { seed })
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    pub fn next_f64(&mut self) -> f64 {
        ((self.next_u64() >> 11) as f64) / ((1u64 << 53) as f64)
    }
}

/// 6-rank competitive tier & skill eligibility across all formats:
/// - Bronze (`rank 0`): `starter | budget | rogue | brew`, `skill 1..=3`
/// - Silver (`rank 1`): `budget | rogue | brew | tier2`, `skill 1..=5` (no Tier-1 s7/s8)
/// - Gold (`rank 2`): `rogue | brew | tier2 | meta`, `skill 3..=7`
/// - Platinum (`rank 3`): `tier2 | meta | rogue` (no starters or brews), `skill 5..=7`
/// - Diamond (`rank 4`): `meta | tier2`, `skill 7..=8`
/// - Mythic (`rank 5`): `meta | tier2`, `skill 7..=8` (strongly preferring `skill == 8` bosses)
pub fn is_bracket_eligible(bot: &BotEntry, rank_idx: usize) -> bool {
    let tier = bot.effective_tier();
    match rank_idx {
        0 => (1..=3).contains(&bot.skill) && matches!(tier.as_str(), "starter" | "budget" | "rogue" | "brew"),
        1 => (1..=5).contains(&bot.skill) && matches!(tier.as_str(), "budget" | "rogue" | "brew" | "tier2"),
        2 => (3..=7).contains(&bot.skill) && matches!(tier.as_str(), "rogue" | "brew" | "tier2" | "meta"),
        3 => (5..=7).contains(&bot.skill) && matches!(tier.as_str(), "tier2" | "meta" | "rogue"),
        4 | 5 => (7..=8).contains(&bot.skill) && matches!(tier.as_str(), "meta" | "tier2"),
        _ => (7..=8).contains(&bot.skill) && matches!(tier.as_str(), "meta" | "tier2"),
    }
}

/// Safe secondary widening filter used ONLY when a format's strict bracket pool has fewer than
/// `min_decks` distinct decks (e.g. Commander/Brawl/Legacy Bronze lacking brews, or minimal test rosters).
fn is_bracket_fallback_eligible(bot: &BotEntry, rank_idx: usize) -> bool {
    let tier = bot.effective_tier();
    match rank_idx {
        // Still never meta and never skill > 3
        0 => bot.skill <= 3 && tier != "meta",
        // Still never Tier-1 s7/s8
        1 => bot.skill <= 5 && !(tier == "meta" && bot.skill >= 7),
        2 => tier != "starter" && bot.skill <= 7,
        3 => !matches!(tier.as_str(), "starter" | "brew") && bot.skill <= 7,
        4 => bot.skill >= 5 && !matches!(tier.as_str(), "starter" | "brew"),
        _ => !matches!(tier.as_str(), "starter" | "brew"),
    }
}

fn distinct_deck_count(bots: &[&BotEntry]) -> usize {
    bots.iter().map(|b| b.deck_key()).collect::<HashSet<_>>().len()
}

/// Resolves the rank-appropriate candidate source slice for a format/queue.
fn rank_source_bots<'a>(all_raw: &[&'a BotEntry], rank_idx: usize, min_decks: usize) -> Vec<&'a BotEntry> {
    let strict: Vec<&BotEntry> = all_raw.iter().copied().filter(|b| is_bracket_eligible(b, rank_idx)).collect();
    let want = min_decks.max(1);

    // In Mythic, if enough distinct skill-8 Mythic Bosses exist on their own, combine them with
    // elite skill-7 meta decks above the Mythic floor so Mythic Bosses dominate without losing diversity.
    if rank_idx >= 5 {
        let bosses: Vec<&BotEntry> = strict.iter().copied().filter(|b| b.skill >= 8).collect();
        if distinct_deck_count(&bosses) >= want {
            let floor = rank_profile(5).elo_floor.unwrap_or(1560.0);
            let mut elite: Vec<&BotEntry> = bosses;
            for &b in &strict {
                if b.skill == 7 && b.effective_tier() == "meta" && b.start_rating().rating >= floor {
                    elite.push(b);
                }
            }
            return elite;
        }
    }

    if distinct_deck_count(&strict) >= want {
        return strict;
    }
    let fallback: Vec<&BotEntry> =
        all_raw.iter().copied().filter(|b| is_bracket_fallback_eligible(b, rank_idx)).collect();
    if distinct_deck_count(&fallback) > distinct_deck_count(&strict) {
        return fallback;
    }
    if !strict.is_empty() {
        return strict;
    }
    // Last-resort safeguard for Bronze in tiny synthetic test rosters (never meta or skill >= 7 if any other exists)
    if rank_idx == 0 {
        let non_meta: Vec<&BotEntry> =
            all_raw.iter().copied().filter(|b| b.skill < 7 && b.effective_tier() != "meta").collect();
        if !non_meta.is_empty() {
            return non_meta;
        }
    }
    all_raw.to_vec()
}

#[derive(Debug, Default)]
struct HistorySignals {
    last_bot_id: Option<String>,
    last_deck: Option<String>,
    last_family: Option<String>,
    last_lost_archetype: Option<String>,
    last_colors: Option<String>,
    lost_decks: HashSet<String>,
    recent_decks: HashSet<String>,
    recent_families: HashSet<String>,
    recent_pilot_names: HashSet<String>,
    seen_fresh_decks: HashSet<String>,
    arch_hist_10: HashMap<String, usize>,
    loss_streak: usize,
}

fn build_history_signals(roster: &LadderRoster, recent: &[GameRow]) -> HistorySignals {
    let mut sig = HistorySignals::default();
    for g in recent {
        if g.status == "lost" {
            sig.loss_streak += 1;
        } else {
            break;
        }
    }
    for (i, g) in recent.iter().take(FRESH_WINDOW).enumerate() {
        let met = roster.bot(&g.bot);
        let deck_ref = g
            .bot_deck_variant
            .as_deref()
            .and_then(|v| v.split('|').next())
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .or_else(|| met.map(|b| b.deck_key().to_string()))
            .unwrap_or_else(|| g.bot.clone());
        let family = met.map(BotEntry::effective_family).unwrap_or_else(|| deck_ref.clone());
        let arch = g
            .bot_archetype
            .as_deref()
            .filter(|s| !s.is_empty())
            .map(|s| s.to_lowercase())
            .or_else(|| met.map(BotEntry::effective_archetype))
            .unwrap_or_default();
        let colors = met.map(|b| b.colors.clone()).unwrap_or_default();

        if i == 0 {
            sig.last_bot_id = Some(g.bot.clone());
            sig.last_deck = Some(deck_ref.clone());
            sig.last_family = Some(family.clone());
            sig.last_colors = Some(colors);
            if g.status == "lost" && !arch.is_empty() {
                sig.last_lost_archetype = Some(arch.clone());
            }
        }
        if i < LOSS_DECK_COOLDOWN && g.status == "lost" {
            sig.lost_decks.insert(deck_ref.clone());
        }
        if i < RECENT_DECK_COOLDOWN {
            sig.recent_decks.insert(deck_ref.clone());
        }
        if i < FAMILY_COOLDOWN {
            sig.recent_families.insert(family);
        }
        if i < 4 {
            if let Some(name) = g.opponent_name.as_deref().filter(|s| !s.is_empty()) {
                sig.recent_pilot_names.insert(name.to_lowercase());
            }
        }
        if i < ARCHETYPE_WINDOW && !arch.is_empty() {
            *sig.arch_hist_10.entry(arch).or_default() += 1;
        }
        sig.seen_fresh_decks.insert(deck_ref);
    }
    sig
}

/// Deduplicates bots by `deck_key`, picking the skill variant closest to `target`
/// (in Mythic, always preferring `skill >= 8` Mythic Bosses over lower-skill copies of the same deck).
fn dedupe_by_deck<'a>(bots: &[&'a BotEntry], target: f64, rank_idx: usize) -> Vec<&'a BotEntry> {
    let mut best: HashMap<&'a str, &'a BotEntry> = HashMap::new();
    for &b in bots {
        let key = b.deck_key();
        let r = b.start_rating().rating;
        let replace = match best.get(key) {
            None => true,
            Some(prev) => {
                if rank_idx >= 5 && (b.skill >= 8) != (prev.skill >= 8) {
                    b.skill >= 8
                } else {
                    let da = (r - target).abs();
                    let db = (prev.start_rating().rating - target).abs();
                    if (da - db).abs() > 1e-6 {
                        da < db
                    } else if b.skill != prev.skill && rank_idx >= 4 {
                        b.skill > prev.skill
                    } else {
                        b.id < prev.id
                    }
                }
            }
        };
        if replace {
            best.insert(key, b);
        }
    }
    let mut out: Vec<&'a BotEntry> = best.into_values().collect();
    out.sort_by(|a, b| a.start_rating().rating.total_cmp(&b.start_rating().rating).then_with(|| a.id.cmp(&b.id)));
    out
}

/// Widens the rating window around `target` until it holds at least `min_decks` distinct decks.
/// For Diamond/Mythic, enforces the rank's minimum Elo floor when at least `min_decks` distinct
/// decks meet the floor, falling back to the highest-rated distinct decks only when needed to
/// preserve `MIN_DISTINCT_DECKS`.
pub fn candidates_by_deck<'a>(
    roster: &'a LadderRoster,
    format: &str,
    queue: &str,
    target: f64,
    rank_idx: usize,
    min_decks: usize,
) -> Vec<&'a BotEntry> {
    let all_raw = roster.bots_for(format, queue);
    if all_raw.is_empty() {
        return Vec::new();
    }
    let source = rank_source_bots(&all_raw, rank_idx, min_decks);
    let prof = rank_profile(rank_idx);

    let all_unique = dedupe_by_deck(&source, target, rank_idx);
    let want = min_decks.max(1).min(all_unique.len());

    // Enforce Elo floor on candidates when enough distinct decks meet it
    let floored_source: Vec<&BotEntry> = if let Some(floor) = prof.elo_floor {
        let above_floor: Vec<&BotEntry> = source.iter().copied().filter(|b| b.start_rating().rating >= floor).collect();
        if distinct_deck_count(&above_floor) >= want {
            above_floor
        } else {
            source
        }
    } else {
        source
    };

    // In Mythic/Diamond when target exceeds most calibrated ratings, anchor window widening
    // from the top of the pool downward so the strongest decks are always selected first.
    let mut below = BELOW_WINDOW;
    let mut above = ABOVE_WINDOW;

    loop {
        let mut in_window: Vec<&BotEntry> = Vec::new();
        for &b in &floored_source {
            let r = b.start_rating().rating;
            if r >= target - below && r <= target + above {
                in_window.push(b);
            }
        }
        let deduped = dedupe_by_deck(&in_window, target, rank_idx);
        if deduped.len() >= want || below > 2500.0 {
            return if deduped.is_empty() { all_unique } else { deduped };
        }
        below += WINDOW_WIDEN;
        above += WINDOW_WIDEN;
    }
}

fn filter_bots<'a>(
    candidates: &[&'a BotEntry],
    last_bot: Option<&str>,
    last_deck: Option<&str>,
    last_family: Option<&str>,
    lost_decks: Option<&HashSet<String>>,
    recent_decks: Option<&HashSet<String>>,
    recent_families: Option<&HashSet<String>>,
) -> Vec<&'a BotEntry> {
    candidates
        .iter()
        .copied()
        .filter(|b| {
            let dk = b.deck_key();
            let fam = b.effective_family();
            if last_bot.is_some_and(|lb| lb == b.id) {
                return false;
            }
            if last_deck.is_some_and(|ld| ld == dk) {
                return false;
            }
            if last_family.is_some_and(|lf| lf == fam) {
                return false;
            }
            if lost_decks.is_some_and(|s| s.contains(dk)) {
                return false;
            }
            if recent_decks.is_some_and(|s| s.contains(dk)) {
                return false;
            }
            if recent_families.is_some_and(|s| s.contains(&fam)) {
                return false;
            }
            true
        })
        .collect()
}

fn weighted_pick<'a>(
    pool: &[&'a BotEntry],
    target_rating: f64,
    rank_idx: usize,
    sig: &HistorySignals,
    rng: &mut MatchRng,
) -> &'a BotEntry {
    if pool.len() == 1 {
        return pool[0];
    }
    // When target exceeds the highest bot in the pool, anchor Gaussian center near the pool ceiling
    // so top decks stay differentiated instead of collapsing to the 0.05 floor.
    let max_pool_rating = pool.iter().map(|b| b.start_rating().rating).fold(f64::NEG_INFINITY, f64::max);
    let center = if max_pool_rating.is_finite() && target_rating > max_pool_rating + 40.0 {
        max_pool_rating + 40.0
    } else {
        target_rating
    };

    let mut weights = Vec::with_capacity(pool.len());
    let mut total = 0.0;
    for &b in pool {
        let diff = b.start_rating().rating - center;
        let w_rating = (-(diff * diff) / (2.0 * RATING_SIGMA * RATING_SIGMA)).exp().max(0.05);

        let arch = b.effective_archetype();
        let count_10 = sig.arch_hist_10.get(&arch).copied().unwrap_or(0) as f64;
        // 10-game anti-monoculture histogram weighting
        let mut w_arch = 1.0 / (1.0 + 0.9 * count_10).powf(1.5);
        if sig.last_lost_archetype.as_deref() == Some(arch.as_str()) {
            w_arch *= if sig.loss_streak >= 2 { 0.15 } else { 0.25 };
        }

        let w_color =
            if !b.colors.is_empty() && sig.last_colors.as_deref() == Some(b.colors.as_str()) { 0.65 } else { 1.0 };

        let w_fresh = if sig.seen_fresh_decks.contains(b.deck_key()) { 1.0 } else { W_FRESH };

        // Competitive tier/boss weighting at Diamond and Mythic
        let w_rank = if rank_idx >= 5 {
            let boss_mul = if b.skill >= 8 { 2.5 } else { 1.0 };
            let meta_mul = if b.effective_tier() == "meta" { 1.3 } else { 1.0 };
            boss_mul * meta_mul
        } else if rank_idx == 4 {
            let boss_mul = if b.skill >= 8 { 1.3 } else { 1.0 };
            let meta_mul = if b.effective_tier() == "meta" { 1.15 } else { 1.0 };
            boss_mul * meta_mul
        } else {
            1.0
        };

        let w = w_rating * w_arch * w_color * w_fresh * w_rank;
        weights.push(w);
        total += w;
    }

    if total <= 0.0 {
        return pool[(rng.next_u64() as usize) % pool.len()];
    }
    let roll = rng.next_f64() * total;
    let mut acc = 0.0;
    for (i, w) in weights.iter().enumerate() {
        acc += *w;
        if roll <= acc {
            return pool[i];
        }
    }
    pool[pool.len() - 1]
}

/// Picks a single bot from the roster (used directly by Monte Carlo diversity tests and production matchmaking).
pub fn pick_bot<'a>(
    roster: &'a LadderRoster,
    format: &str,
    queue: &str,
    player_rating: f64,
    player_step: i64,
    recent: &[GameRow],
    rng: &mut MatchRng,
) -> Option<&'a BotEntry> {
    let rank_idx = rank_index(player_step);
    let sig = build_history_signals(roster, recent);
    let target = effective_target(player_rating, rank_idx, sig.loss_streak);

    let window = candidates_by_deck(roster, format, queue, target, rank_idx, MIN_DISTINCT_DECKS);
    if window.is_empty() {
        return None;
    }

    let last_bot = sig.last_bot_id.as_deref();
    let last_deck = sig.last_deck.as_deref();
    let last_fam = sig.last_family.as_deref();

    // Tier 1: strict family + recent + lost cooldowns inside rating window
    let mut pool = filter_bots(
        &window,
        last_bot,
        last_deck,
        last_fam,
        Some(&sig.lost_decks),
        Some(&sig.recent_decks),
        Some(&sig.recent_families),
    );
    // Tier 2: relax 3-game family cooldown (keep back-to-back family ban + lost/recent deck cooldown)
    if pool.len() < 2 {
        let t2 =
            filter_bots(&window, last_bot, last_deck, last_fam, Some(&sig.lost_decks), Some(&sig.recent_decks), None);
        if t2.len() >= 2 {
            pool = t2;
        }
    }
    // Tier 3: relax recent-win deck cooldown, keep back-to-back family ban + lost deck cooldown
    if pool.is_empty() {
        pool = filter_bots(&window, last_bot, last_deck, last_fam, Some(&sig.lost_decks), None, None);
    }
    // Tier 4: widen to all bracket-eligible unique decks with back-to-back family ban + lost deck cooldown
    if pool.is_empty() {
        let all_raw = roster.bots_for(format, queue);
        let source = rank_source_bots(&all_raw, rank_idx, MIN_DISTINCT_DECKS);
        let all = dedupe_by_deck(&source, target, rank_idx);
        pool = filter_bots(&all, last_bot, last_deck, last_fam, Some(&sig.lost_decks), None, None);
        if pool.is_empty() {
            pool = filter_bots(&all, last_bot, last_deck, last_fam, None, None, None);
        }
        if pool.is_empty() {
            pool = filter_bots(&all, last_bot, last_deck, None, None, None, None);
        }
    }
    if pool.is_empty() {
        pool = window;
    }

    Some(weighted_pick(&pool, target, rank_idx, &sig, rng))
}

/// Checks whether a Community Ghost is eligible for the player's rank, target rating, queue, and recency.
pub fn is_ghost_eligible(
    ghost: &GhostRow,
    rank_idx: usize,
    target: f64,
    queue: &str,
    last_bot_id: Option<&str>,
    recent_decks: &HashSet<String>,
) -> bool {
    let prof = rank_profile(rank_idx);
    // Strict Elo floor in Gold/Platinum/Diamond/Mythic so low-Elo ghosts never dilute high-rank difficulty
    if let Some(floor) = prof.elo_floor {
        if ghost.rating < floor {
            return false;
        }
    }
    // Upper protection in Bronze/Silver so beginners do not face Mythic ghosts
    if rank_idx == 0 && ghost.rating > 1350.0 {
        return false;
    }
    if rank_idx == 1 && ghost.rating > 1480.0 {
        return false;
    }
    let near = (ghost.rating - target).abs() <= 300.0;
    let fresh = last_bot_id != Some(ghost.id.as_str()) && !recent_decks.contains(&ghost.id);
    let has_sb = if queue == "bo3" {
        serde_json::from_str::<Value>(&ghost.deck_json)
            .ok()
            .and_then(|v| v.get("sideboard").and_then(Value::as_array).map(|a| !a.is_empty()))
            .unwrap_or(false)
    } else {
        true
    };
    near && fresh && has_sb
}

/// Picks a complete 1v1 opponent (either a Community Ghost 20% of the time when eligible,
/// or a roster bot with decoupled pilot persona and deterministic flex-slot mutation).
#[allow(clippy::too_many_arguments)]
pub fn pick_opponent(
    roster: &LadderRoster,
    format: &str,
    queue: &str,
    player_rating: f64,
    player_step: i64,
    recent: &[GameRow],
    ghosts: &[GhostRow],
    seed: u64,
) -> Option<MatchPick> {
    let mut rng = MatchRng::new(seed);
    let rank_idx = rank_index(player_step);
    let sig = build_history_signals(roster, recent);
    let target = effective_target(player_rating, rank_idx, sig.loss_streak);

    // Layer 3: Community Ghost mixing (15-25%, target 20%), respecting rank Elo floors and Bo3 sideboards
    if !ghosts.is_empty() && queue != "pod" && rng.next_f64() < GHOST_MIX_PROB {
        let eligible_ghosts: Vec<&GhostRow> = ghosts
            .iter()
            .filter(|g| is_ghost_eligible(g, rank_idx, target, queue, sig.last_bot_id.as_deref(), &sig.recent_decks))
            .collect();
        if !eligible_ghosts.is_empty() {
            let chosen = eligible_ghosts[(rng.next_u64() as usize) % eligible_ghosts.len()];
            let deck: Value = serde_json::from_str(&chosen.deck_json)
                .unwrap_or_else(|_| crate::ladder::roster::fallback_deck_for_format(format, &chosen.deck_name));
            let persona = ghost_persona(chosen);
            let prof = rank_profile(rank_idx);
            let skill = rating_to_ai_skill(chosen.rating, rank_idx).clamp(prof.min_skill, prof.max_skill);
            let ai_pin = ai_pin_for_skill(skill);
            return Some(MatchPick {
                bot_id: chosen.id.clone(),
                opponent_kind: "ghost".into(),
                ghost_owner: Some(chosen.owner.clone()),
                bot: None,
                ghost: Some(chosen.clone()),
                persona,
                base_deck: deck.clone(),
                deck,
                deck_ref: chosen.id.clone(),
                deck_name: chosen.deck_name.clone(),
                deck_variant: Some(format!("{}|ghost", chosen.id)),
                archetype: chosen.archetype.clone(),
                colors: chosen.colors.clone(),
                family: format!("ghost:{}", chosen.id),
                rating: chosen.rating,
                rd: 75.0,
                skill,
                ai_pin: Some(ai_pin.into()),
                ai_playbook: Some(format!("profile:{}", chosen.archetype)),
            });
        }
    }

    let bot = pick_bot(roster, format, queue, player_rating, player_step, recent, &mut rng)?;
    Some(materialize_bot_pick(roster, bot, &sig.recent_pilot_names, rng.next_u64()))
}

/// Picks 3 distinct Commander Pod opponents (distinct deck, distinct family, distinct pilot persona,
/// preferring distinct archetypes) under universal bracket protection.
pub fn pick_pod_opponents(
    roster: &LadderRoster,
    format: &str,
    queue: &str,
    player_rating: f64,
    player_step: i64,
    recent: &[GameRow],
    seed: u64,
) -> Vec<MatchPick> {
    let mut rng = MatchRng::new(seed);
    let rank_idx = rank_index(player_step);
    let sig = build_history_signals(roster, recent);
    let target = effective_target(player_rating, rank_idx, sig.loss_streak);

    let mut used_decks: HashSet<String> = HashSet::new();
    let mut used_families: HashSet<String> = HashSet::new();
    let mut used_pilots: HashSet<String> = sig.recent_pilot_names.clone();
    let mut used_archetypes: HashSet<String> = HashSet::new();
    let mut out: Vec<MatchPick> = Vec::with_capacity(3);

    // Seat 1 from primary matchmaker
    if let Some(primary) = pick_bot(roster, format, queue, player_rating, player_step, recent, &mut rng) {
        let pick = materialize_bot_pick(roster, primary, &used_pilots, rng.next_u64());
        used_decks.insert(primary.deck_key().to_string());
        used_families.insert(primary.effective_family());
        used_pilots.insert(pick.persona.name.to_lowercase());
        used_archetypes.insert(primary.effective_archetype());
        out.push(pick);
    }

    let candidates = candidates_by_deck(roster, format, queue, target, rank_idx, MIN_DISTINCT_DECKS);

    while out.len() < 3 && !candidates.is_empty() {
        // Strict: distinct deck, distinct family, distinct archetype
        let mut pool: Vec<&BotEntry> = candidates
            .iter()
            .copied()
            .filter(|b| {
                !used_decks.contains(b.deck_key())
                    && !used_families.contains(&b.effective_family())
                    && !used_archetypes.contains(&b.effective_archetype())
            })
            .collect();
        // Relax archetype uniqueness, keep distinct deck & family
        if pool.is_empty() {
            pool = candidates
                .iter()
                .copied()
                .filter(|b| !used_decks.contains(b.deck_key()) && !used_families.contains(&b.effective_family()))
                .collect();
        }
        // Relax family uniqueness, keep distinct deck
        if pool.is_empty() {
            pool = candidates.iter().copied().filter(|b| !used_decks.contains(b.deck_key())).collect();
        }
        if pool.is_empty() {
            break;
        }
        let chosen = weighted_pick(&pool, target, rank_idx, &sig, &mut rng);
        let pick = materialize_bot_pick(roster, chosen, &used_pilots, rng.next_u64());
        used_decks.insert(chosen.deck_key().to_string());
        used_families.insert(chosen.effective_family());
        used_pilots.insert(pick.persona.name.to_lowercase());
        used_archetypes.insert(chosen.effective_archetype());
        out.push(pick);
    }
    out
}

fn materialize_bot_pick(roster: &LadderRoster, bot: &BotEntry, avoid_pilots: &HashSet<String>, seed: u64) -> MatchPick {
    let persona = roster.pick_pilot(bot, seed, avoid_pilots);
    let raw_deck = roster.load_deck(&bot.deck, &bot.deck_name, &bot.format);
    let (mutated_deck, flex_label) = roster.apply_flex_mutation(&raw_deck, bot, seed.wrapping_mul(6364136223846793005));
    let rating = bot.start_rating();
    let variant = match flex_label {
        Some(lbl) => Some(format!("{}|{}", bot.deck_key(), lbl)),
        None => Some(bot.deck_key().to_string()),
    };
    let ai_pin = bot.effective_ai_pin().or_else(|| Some(ai_pin_for_skill(bot.skill).to_string()));
    let ai_playbook = bot
        .playbook
        .clone()
        .filter(|s| !s.is_empty())
        .or_else(|| Some(format!("profile:{}", bot.effective_archetype())));
    MatchPick {
        bot_id: bot.id.clone(),
        opponent_kind: "pilot".into(),
        ghost_owner: None,
        bot: Some(bot.clone()),
        ghost: None,
        persona,
        base_deck: mutated_deck.clone(),
        deck: mutated_deck,
        deck_ref: bot.deck_key().to_string(),
        deck_name: bot.deck_name.clone(),
        deck_variant: variant,
        archetype: bot.effective_archetype(),
        colors: bot.colors.clone(),
        family: bot.effective_family(),
        rating: rating.rating,
        rd: rating.rd,
        skill: bot.skill,
        ai_pin,
        ai_playbook,
    }
}

fn rating_to_ai_skill(rating: f64, rank_idx: usize) -> i64 {
    if rank_idx >= 5 || rating >= 1600.0 {
        8
    } else if rating >= 1480.0 {
        7
    } else if rating >= 1320.0 {
        5
    } else if rating >= 1140.0 {
        3
    } else {
        1
    }
}

fn ai_pin_for_skill(skill: i64) -> &'static str {
    if skill >= 8 {
        "policy=ismcts+net=mythic+hide=1+samples=4+mulligan_net=1+belief_pass=1+belief_ms=1+gumbel_root=1+multi_tree=1+solver=1+fpu_vnode=1+cpuct_dyn=1+act_q_fpu=1+leaf_blend=1000+iters=96+time_ms=800+width=16+budget=10000"
    } else if skill >= 7 {
        "policy=ismcts+net=mythic+hide=1+samples=4+mulligan_net=1+belief_pass=1+belief_ms=1+gumbel_root=1+multi_tree=1+solver=1+fpu_vnode=1+cpuct_dyn=1+act_q_fpu=1+leaf_blend=1000+iters=48+time_ms=450+width=14+budget=8000"
    } else if skill >= 5 {
        "hide=1+samples=4+mulligan_net=1+plans=1"
    } else {
        "hide=1+samples=2+mulligan_net=1"
    }
}
