//! `OpponentsPoisonCountersCount`: total poison counters among all opponents (including defeated
//! opponents, matching Java's `getOpponents(controllerId, true)`).

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::value("OpponentsPoisonCountersCount", opponents_poison_counters)];

fn opponents_poison_counters(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    (0..game.seats()).filter(|&s| s != you && !game.is_ally(you, s)).map(|s| poison(game, s)).sum()
}
