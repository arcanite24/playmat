//! `LastTimeCounterRemovedCondition`: true when the source permanent (or its last known
//! information after leaving the battlefield) has zero time counters on it.

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::condition("LastTimeCounterRemovedCondition", last_time_counter_removed)];

fn last_time_counter_removed(game: &Game, _you: Seat, source: ObjId) -> bool {
    let o = game.obj(source);
    let counters = if o.zone == Zone::Battlefield { &o.counters } else { &o.lki_counters };
    counters.iter().filter(|(n, _)| n == "time").map(|(_, k)| *k).sum::<i32>() == 0
}
