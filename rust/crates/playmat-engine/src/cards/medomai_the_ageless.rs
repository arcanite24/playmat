//! Medomai the Ageless: "Flying. Whenever Medomai the Ageless deals combat damage to a player, take an extra turn
//! after this one. Medomai the Ageless can't attack during extra turns."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("MedomaiTheAgeless.ExtraTurnCondition", is_extra_turn)];

/// `ExtraTurnCondition`: true while the current turn is an extra turn (`game.getState().isExtraTurn()`).
/// Note: `game.extra_turns_after` is set when popping an extra turn and cleared when resuming normal turn order.
fn is_extra_turn(game: &Game, _: Seat, _: ObjId) -> bool {
    game.extra_turns_after.is_some()
}
