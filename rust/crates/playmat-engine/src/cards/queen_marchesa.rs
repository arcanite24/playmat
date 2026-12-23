//! Queen Marchesa: `QueenMarchesaCondition` is true when an opponent is the monarch.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition(
    "QueenMarchesa.QueenMarchesaCondition",
    opponent_is_monarch,
)];

fn opponent_is_monarch(game: &Game, you: Seat, _source: ObjId) -> bool {
    game.monarch.is_some_and(|m| m != you)
}
