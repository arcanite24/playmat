//! Guul Draz Specter: "Flying. Guul Draz Specter gets +3/+3 as long as an opponent has no cards in hand. Whenever
//! Guul Draz Specter deals combat damage to a player, that player discards a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition(
    "GuulDrazSpecter.GuulDrazSpecterCondition",
    opponent_hand_empty,
)];

fn opponent_hand_empty(game: &Game, you: Seat, _source: ObjId) -> bool {
    (0..game.seats()).any(|p| p != you && !game.player(p).lost && game.player(p).hand.is_empty())
}
