//! Full Glicko-2 rating engine matching `Glicko2.java` with:
//! - Idle rating period RD expansion
//! - Frozen bot ratings during human play (bots are never mutated by live human games; outcomes go to telemetry)
//! - 4-player Commander Pod Glicko-2 scored against the mean rating of all 3 pod bots around a `0.375` neutral baseline
//! - PvP human-vs-human dual rating updates

use crate::ladder::seasons::DAY_MS;

pub const SCALE: f64 = 173.7178;
pub const TAU: f64 = 0.5;
pub const START_VOLATILITY: f64 = 0.06;
pub const MAX_RD: f64 = 350.0;
pub const PLAYER_MIN_RD: f64 = 50.0;
pub const BOT_MIN_RD: f64 = 30.0;
pub const START_RATING: f64 = 1200.0;
pub const LEAGUE_START_RATING: f64 = 1000.0;
pub const PERIOD_MS: i64 = DAY_MS;
pub const MAX_IDLE_PERIODS: i64 = 365;
/// Neutral expected score for an equal-skill player in a 4-player pod:
/// (1.0 + 0.5 + 0.0 + 0.0) / 4 = 0.375.
pub const POD_NEUTRAL_BASELINE: f64 = 0.375;

const EPSILON: f64 = 0.000001;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rating {
    pub rating: f64,
    pub rd: f64,
    pub volatility: f64,
}

impl Rating {
    pub fn new(rating: f64, rd: f64, volatility: f64) -> Self {
        Self { rating, rd, volatility }
    }

    pub fn start_for_queue(queue: &str) -> Self {
        let r = if queue == "league" { LEAGUE_START_RATING } else { START_RATING };
        Self::new(r, MAX_RD, START_VOLATILITY)
    }

    /// Expands RD for idle days since `updated_ms` without mutating rating or volatility.
    pub fn with_idle_decay(self, updated_ms: i64, now_ms: i64, min_rd: f64) -> Self {
        let periods = ((now_ms - updated_ms) / PERIOD_MS).clamp(0, MAX_IDLE_PERIODS);
        if periods <= 0 || self.rd >= MAX_RD {
            return self;
        }
        let mut current = self;
        for _ in 0..periods {
            if current.rd >= MAX_RD {
                break;
            }
            current = update_rating(current, &[], min_rd);
        }
        current
    }
}

#[derive(Debug, Clone, Copy)]
pub struct GameOutcome {
    pub opponent: Rating,
    pub score: f64,
}

fn g(phi: f64) -> f64 {
    1.0 / (1.0 + 3.0 * phi * phi / (std::f64::consts::PI * std::f64::consts::PI)).sqrt()
}

fn expected_1v1(mu: f64, mu_j: f64, phi_j: f64) -> f64 {
    1.0 / (1.0 + (-g(phi_j) * (mu - mu_j)).exp())
}

/// Expected score in a 4-player Commander Pod against the mean pod opponent rating,
/// centered at `POD_NEUTRAL_BASELINE` (`0.375`) when `mu == mu_j`.
pub fn expected_pod(player: Rating, mean_opp: Rating) -> f64 {
    let mu = (player.rating - 1500.0) / SCALE;
    let mu_j = (mean_opp.rating - 1500.0) / SCALE;
    let phi_j = mean_opp.rd / SCALE;
    expected_with_baseline(mu, mu_j, phi_j, POD_NEUTRAL_BASELINE)
}

fn expected_with_baseline(mu: f64, mu_j: f64, phi_j: f64, baseline: f64) -> f64 {
    // At mu == mu_j: 1 / (1 + ((1 - b) / b) * exp(0)) = b
    let odds = (1.0 - baseline) / baseline;
    1.0 / (1.0 + odds * (-g(phi_j) * (mu - mu_j)).exp())
}

fn f_vol(x: f64, delta: f64, phi: f64, v: f64, a: f64) -> f64 {
    let ex = x.exp();
    let d = phi * phi + v + ex;
    ex * (delta * delta - phi * phi - v - ex) / (2.0 * d * d) - (x - a) / (TAU * TAU)
}

fn illinois_volatility(sigma: f64, delta: f64, phi: f64, v: f64) -> f64 {
    let a = (sigma * sigma).ln();
    let mut big_a = a;
    let mut big_b = if delta * delta > phi * phi + v {
        (delta * delta - phi * phi - v).ln()
    } else {
        let mut k = 1.0;
        while f_vol(a - k * TAU, delta, phi, v, a) < 0.0 && k < 100.0 {
            k += 1.0;
        }
        a - k * TAU
    };
    let mut f_a = f_vol(big_a, delta, phi, v, a);
    let mut f_b = f_vol(big_b, delta, phi, v, a);
    let mut iters = 0;
    while (big_b - big_a).abs() > EPSILON && iters < 100 {
        iters += 1;
        let denom = f_b - f_a;
        if denom.abs() < 1e-12 {
            break;
        }
        let big_c = big_a + (big_a - big_b) * f_a / denom;
        let f_c = f_vol(big_c, delta, phi, v, a);
        if f_c * f_b <= 0.0 {
            big_a = big_b;
            f_a = f_b;
        } else {
            f_a /= 2.0;
        }
        big_b = big_c;
        f_b = f_c;
    }
    (big_a / 2.0).exp().clamp(0.01, 0.25)
}

/// Full Glicko-2 update for 1v1 results (or empty slice for idle RD growth).
pub fn update_rating(player: Rating, results: &[GameOutcome], min_rd: f64) -> Rating {
    let mu = (player.rating - 1500.0) / SCALE;
    let phi = (player.rd / SCALE).max(0.05);
    let sigma = player.volatility.clamp(0.01, 0.25);

    if results.is_empty() {
        let grown = (phi * phi + sigma * sigma).sqrt() * SCALE;
        return Rating::new(player.rating, grown.clamp(min_rd, MAX_RD), sigma);
    }

    let mut v_inv = 0.0;
    let mut sum = 0.0;
    for res in results {
        let mu_j = (res.opponent.rating - 1500.0) / SCALE;
        let phi_j = (res.opponent.rd / SCALE).max(0.05);
        let g_j = g(phi_j);
        let e_j = expected_1v1(mu, mu_j, phi_j);
        v_inv += g_j * g_j * e_j * (1.0 - e_j);
        sum += g_j * (res.score - e_j);
    }
    if v_inv <= 1e-12 {
        return player;
    }
    let v = 1.0 / v_inv;
    let delta = v * sum;
    let new_sigma = illinois_volatility(sigma, delta, phi, v);
    let phi_star = (phi * phi + new_sigma * new_sigma).sqrt();
    let new_phi = 1.0 / (1.0 / (phi_star * phi_star) + 1.0 / v).sqrt();
    let new_mu = mu + new_phi * new_phi * sum;

    Rating::new((new_mu * SCALE + 1500.0).clamp(100.0, 3500.0), (new_phi * SCALE).clamp(min_rd, MAX_RD), new_sigma)
}

/// 4-player Commander Pod Glicko-2 update: scores the human against the mean rating/RD
/// of all 3 pod opponents around the `0.375` neutral baseline.
/// `placement`: 1 -> score 1.0, 2 -> score 0.5, 3 or 4 -> score 0.0.
pub fn update_pod_rating(player: Rating, pod_opponents: &[Rating], placement: i64, min_rd: f64) -> Rating {
    if pod_opponents.is_empty() {
        return player;
    }
    let n = pod_opponents.len() as f64;
    let mean_rating = pod_opponents.iter().map(|r| r.rating).sum::<f64>() / n;
    let mean_rd = pod_opponents.iter().map(|r| r.rd).sum::<f64>() / n;
    let score = match placement {
        1 => 1.0,
        2 => 0.5,
        _ => 0.0,
    };

    let mu = (player.rating - 1500.0) / SCALE;
    let phi = (player.rd / SCALE).max(0.05);
    let sigma = player.volatility.clamp(0.01, 0.25);

    let mu_j = (mean_rating - 1500.0) / SCALE;
    let phi_j = (mean_rd / SCALE).max(0.05);
    let g_j = g(phi_j);
    let e_j = expected_with_baseline(mu, mu_j, phi_j, POD_NEUTRAL_BASELINE);
    let v_inv = g_j * g_j * e_j * (1.0 - e_j);
    if v_inv <= 1e-12 {
        return player;
    }
    let v = 1.0 / v_inv;
    let sum = g_j * (score - e_j);
    let delta = v * sum;
    let new_sigma = illinois_volatility(sigma, delta, phi, v);
    let phi_star = (phi * phi + new_sigma * new_sigma).sqrt();
    let new_phi = 1.0 / (1.0 / (phi_star * phi_star) + 1.0 / v).sqrt();
    let new_mu = mu + new_phi * new_phi * sum;

    Rating::new((new_mu * SCALE + 1500.0).clamp(100.0, 3500.0), (new_phi * SCALE).clamp(min_rd, MAX_RD), new_sigma)
}

/// Backward-compatible single-game Glicko-2 helper exported by `ladder`.
pub fn update_glicko2(rating: f64, rd: f64, opp_rating: f64, opp_rd: f64, score: f64) -> (f64, f64) {
    let updated = update_rating(
        Rating::new(rating, rd, START_VOLATILITY),
        &[GameOutcome { opponent: Rating::new(opp_rating, opp_rd, START_VOLATILITY), score }],
        35.0,
    );
    (updated.rating, updated.rd)
}
