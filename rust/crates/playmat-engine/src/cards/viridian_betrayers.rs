//! Viridian Betrayers: `PoisonedCondition` is true when an opponent still in the game has one or more poison counters.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition(
    "ViridianBetrayers.PoisonedCondition",
    opponent_poisoned,
)];

fn opponent_poisoned(game: &Game, you: Seat, _source: ObjId) -> bool {
    (0..game.seats()).any(|seat| {
        seat != you
            && !game.player(seat).lost
            && game
                .player(seat)
                .counters
                .iter()
                .filter(|(k, _)| k == "poison")
                .map(|(_, c)| *c)
                .sum::<i32>()
                > 0
    })
}
