//! Keldon Twilight: "At the beginning of each player's end step, if no creatures attacked this turn, that player
//! sacrifices a creature they controlled since the beginning of the turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("KeldonTwilight.KeldonTwilightCondition", no_attackers)];

fn no_attackers(game: &Game, _you: Seat, _source: ObjId) -> bool {
    game.attacked_this_turn.is_empty()
}
