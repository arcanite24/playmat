//! Roku's Mastery: "Roku's Mastery deals X damage to target creature. If X is 4 or greater, scry 2."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("RokusMastery.RokusMasteryCondition", holds)];

fn holds(game: &Game, _you: Seat, source: ObjId) -> bool {
    game.stack
        .iter()
        .rev()
        .find(|i| i.card == source && i.ability.is_none())
        .is_some_and(|i| i.x >= 4)
}
