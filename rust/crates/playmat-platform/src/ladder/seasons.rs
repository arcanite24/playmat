//! Calendar UTC seasons (`2026-11-01` anchor, 2 months by default) and full `LadderRank`
//! progression (Bronze 4 -> Mythic, 4 tiers x 4 pips, streaks through Gold, tier/rank floors,
//! 4-player Commander Pod placement scoring, and season-end placement resets).

use crate::support::days_from_civil;
use std::sync::OnceLock;

/// Howard Hinnant's civil-from-days algorithm (UTC, inverse of `days_from_civil`).
fn civil_from_days(z: i64) -> (i32, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + i64::from(m <= 2);
    (year as i32, m as u32, d as u32)
}

pub const RANKS: [&str; 6] = ["bronze", "silver", "gold", "platinum", "diamond", "mythic"];
pub const TIERS: i64 = 4;
pub const PIPS: i64 = 4;
pub const RANK_STEPS: i64 = TIERS * PIPS; // 16
pub const MYTHIC_STEP: i64 = 5 * RANK_STEPS; // 80
pub const STREAK: i64 = 3;
pub const LAST_STREAK_RANK: usize = 2; // Gold
pub const DAY_MS: i64 = 24 * 60 * 60 * 1000;

pub const DEFAULT_START_YEAR: i32 = 2026;
pub const DEFAULT_START_MONTH: u32 = 11;
pub const DEFAULT_START_DAY: u32 = 1;
pub const DEFAULT_MONTHS: i32 = 2;

/// UTC calendar schedule for ranked seasons (0-indexed; displayed as "Season 1", "Season 2", ...).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Seasons {
    pub start_year: i32,
    pub start_month: u32,
    pub start_day: u32,
    pub months: i32,
}

impl Default for Seasons {
    fn default() -> Self {
        Self {
            start_year: DEFAULT_START_YEAR,
            start_month: DEFAULT_START_MONTH,
            start_day: DEFAULT_START_DAY,
            months: DEFAULT_MONTHS,
        }
    }
}

impl Seasons {
    pub fn new(start_year: i32, start_month: u32, start_day: u32, months: i32) -> Result<Self, String> {
        if !(1..=24).contains(&months) {
            return Err(format!("A season must be 1 to 24 months long, not {months}"));
        }
        if !(1..=12).contains(&start_month) || !(1..=31).contains(&start_day) {
            return Err("Invalid season start date".into());
        }
        Ok(Self { start_year, start_month, start_day, months })
    }

    pub fn from_env() -> Self {
        static GLOBAL: OnceLock<Seasons> = OnceLock::new();
        *GLOBAL.get_or_init(|| {
            let start = std::env::var("XMAGE_SEASON_START").ok();
            let months = std::env::var("XMAGE_SEASON_MONTHS").ok();
            Self::from_settings(start.as_deref(), months.as_deref())
        })
    }

    pub fn from_settings(start_text: Option<&str>, months_text: Option<&str>) -> Self {
        let mut s = Self::default();
        if let Some(raw) = start_text.map(str::trim).filter(|t| !t.is_empty()) {
            if let Some((y, m, d)) = parse_iso_date(raw) {
                s.start_year = y;
                s.start_month = m;
                s.start_day = d;
            }
        }
        if let Some(raw) = months_text.map(str::trim).filter(|t| !t.is_empty()) {
            if let Ok(m) = raw.parse::<i32>() {
                if (1..=24).contains(&m) {
                    s.months = m;
                }
            }
        }
        s
    }

    /// 0-indexed season for `now_ms` (UTC); returns 0 before the anchor start date.
    pub fn index(&self, now_ms: i64) -> i64 {
        let days = now_ms.div_euclid(DAY_MS);
        let (y, m, d) = civil_from_days(days);
        let start_days =
            days_from_civil(i64::from(self.start_year), i64::from(self.start_month), i64::from(self.start_day));
        if days < start_days {
            return 0;
        }
        let mut total_months = (y - self.start_year) * 12 + (m as i32 - self.start_month as i32);
        if d < self.start_day {
            total_months -= 1;
        }
        i64::from((total_months / self.months).max(0))
    }

    /// UTC epoch milliseconds when `season` begins.
    pub fn starts_at(&self, season: i64) -> i64 {
        let add = season.max(0) * i64::from(self.months);
        let (y, m, d) = add_months(self.start_year, self.start_month, self.start_day, add);
        days_from_civil(i64::from(y), i64::from(m), i64::from(d)) * DAY_MS
    }

    /// UTC epoch milliseconds when `season` ends (start of `season + 1`).
    pub fn ends_at(&self, season: i64) -> i64 {
        self.starts_at(season + 1)
    }

    /// Whole days remaining until `season` ends, at least 1.
    pub fn days_left(&self, season: i64, now_ms: i64) -> i64 {
        let ends = self.ends_at(season);
        ((ends - now_ms + DAY_MS - 1) / DAY_MS).max(1)
    }

    pub fn name(season: i64) -> String {
        format!("Season {}", season + 1)
    }
}

fn parse_iso_date(text: &str) -> Option<(i32, u32, u32)> {
    let mut parts = text.split('-');
    let y: i32 = parts.next()?.parse().ok()?;
    let m: u32 = parts.next()?.parse().ok()?;
    let d: u32 = parts.next()?.parse().ok()?;
    if parts.next().is_some() || !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    Some((y, m, d))
}

fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 {
                29
            } else {
                28
            }
        }
        _ => 30,
    }
}

fn add_months(year: i32, month: u32, day: u32, months_to_add: i64) -> (i32, u32, u32) {
    let zero_based = i64::from(year) * 12 + i64::from(month - 1) + months_to_add;
    let new_year = zero_based.div_euclid(12) as i32;
    let new_month = (zero_based.rem_euclid(12) + 1) as u32;
    let new_day = day.min(days_in_month(new_year, new_month));
    (new_year, new_month, new_day)
}

/// Rank index `0..=5` (`bronze` .. `mythic`).
pub fn rank_index(step: i64) -> usize {
    (step.max(0) / RANK_STEPS).min(5) as usize
}

pub fn rank_name(step: i64) -> &'static str {
    RANKS[rank_index(step)]
}

/// Tier `4` (lowest) to `1`; `0` in Mythic.
pub fn tier(step: i64) -> i64 {
    if step >= MYTHIC_STEP {
        return 0;
    }
    TIERS - (step.max(0) % RANK_STEPS) / PIPS
}

/// Pips filled inside the current tier `0..=3`; `0` in Mythic.
pub fn pips(step: i64) -> i64 {
    if step >= MYTHIC_STEP {
        return 0;
    }
    step.max(0) % PIPS
}

/// Human-readable rank label: `"Gold 2"`, `"Mythic"`.
pub fn label(step: i64) -> String {
    let name = rank_name(step);
    let mut chars = name.chars();
    let title = match chars.next() {
        Some(first) => format!("{}{}", first.to_ascii_uppercase(), chars.as_str()),
        None => String::new(),
    };
    if step >= MYTHIC_STEP {
        title
    } else {
        format!("{title} {}", tier(step))
    }
}

/// Lowest label a single loss cannot drop the player below.
pub fn floor_label(step: i64) -> String {
    let s = step.max(0);
    if s >= MYTHIC_STEP {
        return "Mythic".into();
    }
    let idx = rank_index(s);
    if idx == 0 {
        label(s)
    } else if idx == 1 {
        label(s - pips(s))
    } else {
        label((idx as i64) * RANK_STEPS)
    }
}

/// Where a new season places a player from where they ended the previous season:
/// Mythic/Diamond -> Platinum 4 (48), Platinum -> Gold 4 (32), Gold -> Silver 4 (16),
/// Silver -> Bronze 1 (12), Bronze stays unchanged.
pub fn placement(step: i64) -> i64 {
    let s = step.max(0);
    let rank = rank_index(s);
    if rank >= 4 {
        3 * RANK_STEPS
    } else if rank >= 1 {
        let base = ((rank - 1) as i64) * RANK_STEPS + if rank == 1 { (TIERS - 1) * PIPS } else { 0 };
        s.min(base)
    } else {
        s
    }
}

/// Tiers crossed when peak advances from `peak_before` to `peak_after` (used by League tier pack rewards).
pub fn tiers_gained(peak_before: i64, peak_after: i64, first_game: bool) -> Vec<i64> {
    if peak_after <= peak_before && !first_game {
        return Vec::new();
    }
    let before_tier = if first_game { 0 } else { peak_before.max(0) / PIPS };
    let after_tier = (peak_after.max(0) / PIPS).min(MYTHIC_STEP / PIPS);
    if after_tier <= before_tier {
        return Vec::new();
    }
    ((before_tier + 1)..=after_tier).collect()
}

/// Result of a single game on the visible rank track.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RankMove {
    pub step: i64,
    pub streak: i64,
    pub delta: i64,
    pub bonus: bool,
}

/// 1v1 rank movement: `score` is 1.0 (win), 0.5 (draw), 0.0 (loss).
pub fn after(step: i64, streak: i64, score: f64) -> RankMove {
    let step = step.clamp(0, MYTHIC_STEP);
    if score >= 1.0 {
        let next_streak = streak + 1;
        let bonus = next_streak >= STREAK && rank_index(step) <= LAST_STREAK_RANK;
        let gain = if bonus { 2 } else { 1 };
        let next = (step + gain).min(MYTHIC_STEP);
        return RankMove { step: next, streak: next_streak, delta: next - step, bonus };
    }
    if score <= 0.0 {
        let rank = rank_index(step);
        let next = if rank == 0 || step >= MYTHIC_STEP {
            step
        } else if rank == 1 {
            let tier_floor = step - pips(step);
            (step - 1).max(tier_floor)
        } else {
            let rank_floor = (rank as i64) * RANK_STEPS;
            (step - 1).max(rank_floor)
        };
        return RankMove { step: next, streak: 0, delta: next - step, bonus: false };
    }
    RankMove { step, streak: 0, delta: 0, bonus: false }
}

/// 4-player Commander Pod placement-based rank movement (`placement` in 1..=4):
/// - 1st place: +2 pips (+3 on 3+ streak through Gold), builds streak
/// - 2nd place: +1 pip in Bronze..Gold (keeps streak), +0 in Platinum..Mythic (resets streak)
/// - 3rd place: +0 in Bronze..Gold or Mythic, -1 (respecting rank floor) in Platinum..Diamond
/// - 4th place: same as 1v1 loss
pub fn after_pod(step: i64, streak: i64, placement: i64) -> RankMove {
    let step = step.clamp(0, MYTHIC_STEP);
    let rank = rank_index(step);
    if placement <= 1 {
        let next_streak = streak + 1;
        let bonus = next_streak >= STREAK && rank <= LAST_STREAK_RANK;
        let gain = if bonus { 3 } else { 2 };
        let next = (step + gain).min(MYTHIC_STEP);
        return RankMove { step: next, streak: next_streak, delta: next - step, bonus };
    }
    if placement == 2 {
        if rank <= LAST_STREAK_RANK {
            let next = (step + 1).min(MYTHIC_STEP);
            return RankMove { step: next, streak, delta: next - step, bonus: false };
        }
        return RankMove { step, streak: 0, delta: 0, bonus: false };
    }
    if placement == 3 {
        if rank <= LAST_STREAK_RANK || step >= MYTHIC_STEP {
            return RankMove { step, streak: 0, delta: 0, bonus: false };
        }
        let rank_floor = (rank as i64) * RANK_STEPS;
        let next = (step - 1).max(rank_floor);
        return RankMove { step: next, streak: 0, delta: next - step, bonus: false };
    }
    after(step, 0, 0.0)
}

/// Net pips a finished Limited run awards (at worst -1).
pub fn limited_pips(wins: i64, losses: i64) -> i64 {
    (wins - losses).max(-1)
}

/// Competitive matchmaking difficulty profile for a single rank (`0..=5`: Bronze..Mythic).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RankProfile {
    pub rank_idx: usize,
    pub target_offset: f64,
    pub elo_floor: Option<f64>,
    pub min_skill: i64,
    pub max_skill: i64,
    /// Maximum total negative loss-streak handicap (`0.0` disables loss-streak relief).
    pub max_loss_relief: f64,
}

/// Returns the 6-rank competitive difficulty profile:
/// - Bronze (0): `R - 40`, no floor, skill 1..=3, loss relief up to -75
/// - Silver (1): `R - 25`, no floor, skill 1..=5, loss relief up to -75
/// - Gold (2): `R - 15`, floor 1200, skill 3..=7, loss relief up to -75
/// - Platinum (3): `R + 0`, floor 1350, skill 5..=7, loss relief up to -50
/// - Diamond (4): `R + 25`, floor 1480, skill 7..=8, loss relief capped at -25 (never below floor)
/// - Mythic (5): `R + 40`, floor 1560, skill 7..=8, zero loss-streak handicap
pub fn rank_profile(rank_idx: usize) -> RankProfile {
    match rank_idx {
        0 => RankProfile {
            rank_idx: 0,
            target_offset: -40.0,
            elo_floor: None,
            min_skill: 1,
            max_skill: 3,
            max_loss_relief: 75.0,
        },
        1 => RankProfile {
            rank_idx: 1,
            target_offset: -25.0,
            elo_floor: None,
            min_skill: 1,
            max_skill: 5,
            max_loss_relief: 75.0,
        },
        2 => RankProfile {
            rank_idx: 2,
            target_offset: -15.0,
            elo_floor: Some(1200.0),
            min_skill: 3,
            max_skill: 7,
            max_loss_relief: 75.0,
        },
        3 => RankProfile {
            rank_idx: 3,
            target_offset: 0.0,
            elo_floor: Some(1350.0),
            min_skill: 5,
            max_skill: 7,
            max_loss_relief: 50.0,
        },
        4 => RankProfile {
            rank_idx: 4,
            target_offset: 25.0,
            elo_floor: Some(1480.0),
            min_skill: 7,
            max_skill: 8,
            max_loss_relief: 25.0,
        },
        _ => RankProfile {
            rank_idx: 5,
            target_offset: 40.0,
            elo_floor: Some(1560.0),
            min_skill: 7,
            max_skill: 8,
            max_loss_relief: 0.0,
        },
    }
}

/// Computes the matchmaking target rating for a player given rank index and consecutive losses.
pub fn effective_target(player_rating: f64, rank_idx: usize, loss_streak: usize) -> f64 {
    let prof = rank_profile(rank_idx);
    let relief = if loss_streak >= 2 && prof.max_loss_relief > 0.0 {
        (25.0 * (loss_streak.min(3) as f64)).min(prof.max_loss_relief)
    } else {
        0.0
    };
    let raw = player_rating + prof.target_offset - relief;
    match prof.elo_floor {
        Some(floor) => raw.max(floor),
        None => raw,
    }
}

/// Rating-scaled cosmetic level (used for bot looks on the battlefield).
pub fn level_for_rating(rating: f64) -> u32 {
    let scaled = ((rating - 850.0) / 22.0).round() as i64;
    scaled.clamp(3, 60) as u32
}

/// Skill- and rating-scaled cosmetic level: `skill >= 8` Mythic Bosses display an 85..=100 medallion.
pub fn level_for_bot(rating: f64, skill: i64) -> u32 {
    if skill >= 8 {
        let offset = ((rating - 1500.0) / 18.0).round() as i64;
        (85 + offset.clamp(0, 15)) as u32
    } else {
        level_for_rating(rating)
    }
}

/// Rank-appropriate frame id for a given rating.
pub fn frame_for_rating(rating: f64) -> &'static str {
    if rating >= 1680.0 {
        "frame-crown"
    } else if rating >= 1520.0 {
        "frame-storm"
    } else if rating >= 1360.0 {
        "frame-gold"
    } else if rating >= 1200.0 {
        "frame-silver"
    } else {
        "frame-bronze"
    }
}

/// Skill- and rating-appropriate frame id: `skill >= 8` Mythic Bosses wear the Mythic frame.
pub fn frame_for_bot(rating: f64, skill: i64) -> &'static str {
    if skill >= 8 {
        "frame-mythic"
    } else {
        frame_for_rating(rating)
    }
}
