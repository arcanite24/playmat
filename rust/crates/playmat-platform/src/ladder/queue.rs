//! Toggleable Human-First Matchmaking Queue:
//! - Enqueues human players in `(format, queue)` for `XMAGE_LADDER_QUEUE_WAIT_SECS` (default 10s)
//! - Immediately pairs two humans within `+-250` Elo (widening to `+-450` at half wait / 5s)
//! - Emits `LADDER_QUEUE_STATUS` (`searching` | `cancelled` | `matched`) and `LADDER_MATCH_FOUND`
//! - Seamlessly backfills with `RankedMatchmaker` (pilot or community ghost) when the wait expires

use serde_json::Value;
use std::collections::HashMap;
use std::sync::Mutex;

pub const DEFAULT_WAIT_SECS: u64 = 10;
pub const INITIAL_ELO_RANGE: f64 = 250.0;
pub const WIDENED_ELO_RANGE: f64 = 450.0;
pub const WIDEN_AFTER_SECS: u64 = 5;

pub fn env_wait_secs() -> u64 {
    std::env::var("XMAGE_LADDER_QUEUE_WAIT_SECS")
        .ok()
        .and_then(|v| v.trim().parse::<u64>().ok())
        .map(|s| s.clamp(1, 120))
        .unwrap_or(DEFAULT_WAIT_SECS)
}

#[derive(Debug, Clone)]
pub struct QueueTicket {
    pub user: String,
    pub format: String,
    pub queue: String,
    pub deck: Value,
    pub deck_name: String,
    pub rating: f64,
    pub fast_pacing: bool,
    pub enqueued_at_ms: i64,
    pub last_status_sec: u64,
}

#[derive(Debug)]
#[allow(clippy::large_enum_variant)]
pub enum EnqueueResult {
    Paired(QueueTicket, QueueTicket),
    Queued { wait_secs: u64 },
}

#[derive(Debug, Default)]
pub struct SweepResult {
    pub paired: Vec<(QueueTicket, QueueTicket)>,
    pub expired: Vec<QueueTicket>,
    pub status_updates: Vec<(String, String, String, u64, u64)>, // (user, format, queue, elapsed_secs, wait_secs)
}

pub struct MatchmakingQueue {
    wait_secs: Mutex<u64>,
    tickets: Mutex<HashMap<String, QueueTicket>>, // keyed by lowercase user
}

impl MatchmakingQueue {
    pub fn new(wait_secs: u64) -> Self {
        Self { wait_secs: Mutex::new(wait_secs.clamp(1, 120)), tickets: Mutex::new(HashMap::new()) }
    }

    pub fn from_env() -> Self {
        Self::new(env_wait_secs())
    }

    pub fn wait_secs(&self) -> u64 {
        *self.wait_secs.lock().unwrap()
    }

    pub fn set_wait_secs(&self, secs: u64) {
        *self.wait_secs.lock().unwrap() = secs.clamp(1, 120);
    }

    pub fn len(&self) -> usize {
        self.tickets.lock().unwrap().len()
    }

    pub fn is_empty(&self) -> bool {
        self.tickets.lock().unwrap().is_empty()
    }

    /// Enqueues a human ticket. If a compatible human is already waiting in the same `(format, queue)`
    /// within the Elo range, removes both and returns `EnqueueResult::Paired`.
    pub fn enqueue(&self, ticket: QueueTicket, now_ms: i64) -> EnqueueResult {
        let wait_secs = self.wait_secs();
        let mut map = self.tickets.lock().unwrap();
        let ukey = ticket.user.to_lowercase();
        // Replace any stale ticket for this same user
        map.remove(&ukey);

        if let Some(partner_key) = find_best_partner(&map, &ticket, now_ms, wait_secs) {
            if let Some(partner) = map.remove(&partner_key) {
                return EnqueueResult::Paired(partner, ticket);
            }
        }
        map.insert(ukey, ticket);
        EnqueueResult::Queued { wait_secs }
    }

    /// Cancels a user's active queue ticket, returning the removed ticket if any.
    pub fn cancel(&self, user: &str) -> Option<QueueTicket> {
        self.tickets.lock().unwrap().remove(&user.to_lowercase())
    }

    /// Sweeps waiting tickets at `now_ms`:
    /// 1. Attempts widened Elo pairing (`+-450` after `min(5, wait_secs / 2)` seconds)
    /// 2. Collects tickets whose wait reached `wait_secs` for seamless bot/ghost backfill
    /// 3. Emits periodic 1-second `searching` status updates for remaining tickets
    pub fn sweep(&self, now_ms: i64) -> SweepResult {
        let wait_secs = self.wait_secs();
        let mut res = SweepResult::default();
        let mut map = self.tickets.lock().unwrap();

        // 1. Try pairing any waiting humans whose range has widened
        loop {
            let keys: Vec<String> = map.keys().cloned().collect();
            let mut found_pair: Option<(String, String)> = None;
            'outer: for i in 0..keys.len() {
                let Some(a) = map.get(&keys[i]) else { continue };
                for k_b in &keys[i + 1..] {
                    let Some(b) = map.get(k_b) else { continue };
                    if compatible(a, b, now_ms, wait_secs) {
                        found_pair = Some((keys[i].clone(), k_b.clone()));
                        break 'outer;
                    }
                }
            }
            if let Some((ka, kb)) = found_pair {
                if let (Some(a), Some(b)) = (map.remove(&ka), map.remove(&kb)) {
                    res.paired.push((a, b));
                }
            } else {
                break;
            }
        }

        // 2. Expire tickets past wait_secs
        let expired_keys: Vec<String> = map
            .iter()
            .filter(|(_, t)| ((now_ms - t.enqueued_at_ms).max(0) as u64) >= wait_secs * 1000)
            .map(|(k, _)| k.clone())
            .collect();
        for k in expired_keys {
            if let Some(t) = map.remove(&k) {
                res.expired.push(t);
            }
        }

        // 3. Emit 1-second tick updates for remaining searching tickets
        for t in map.values_mut() {
            let elapsed = ((now_ms - t.enqueued_at_ms).max(0) as u64) / 1000;
            if elapsed > t.last_status_sec {
                t.last_status_sec = elapsed;
                res.status_updates.push((t.user.clone(), t.format.clone(), t.queue.clone(), elapsed, wait_secs));
            }
        }

        res
    }
}

fn allowed_elo_gap(ticket: &QueueTicket, now_ms: i64, wait_secs: u64) -> f64 {
    let elapsed_ms = (now_ms - ticket.enqueued_at_ms).max(0) as u64;
    let widen_ms = WIDEN_AFTER_SECS.min((wait_secs / 2).max(1)) * 1000;
    if elapsed_ms >= widen_ms {
        WIDENED_ELO_RANGE
    } else {
        INITIAL_ELO_RANGE
    }
}

fn compatible(a: &QueueTicket, b: &QueueTicket, now_ms: i64, wait_secs: u64) -> bool {
    if a.format != b.format || a.queue != b.queue {
        return false;
    }
    if a.user.eq_ignore_ascii_case(&b.user) {
        return false;
    }
    let gap = (a.rating - b.rating).abs();
    let max_gap = allowed_elo_gap(a, now_ms, wait_secs).max(allowed_elo_gap(b, now_ms, wait_secs));
    gap <= max_gap
}

fn find_best_partner(
    map: &HashMap<String, QueueTicket>,
    incoming: &QueueTicket,
    now_ms: i64,
    wait_secs: u64,
) -> Option<String> {
    let mut best: Option<(String, f64)> = None;
    for (k, cand) in map {
        if !compatible(cand, incoming, now_ms, wait_secs) {
            continue;
        }
        let gap = (cand.rating - incoming.rating).abs();
        if best.as_ref().is_none_or(|(_, bg)| gap < *bg) {
            best = Some((k.clone(), gap));
        }
    }
    best.map(|(k, _)| k)
}
