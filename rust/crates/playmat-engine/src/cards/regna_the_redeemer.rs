//! Regna, the Redeemer: "At the beginning of each end step, if your team gained life this turn, create two 1/1 white
//! Warrior creature tokens."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::condition("RegnaTheRedeemer.RegnaTheRedeemerCondition", gained_life_this_turn)];

fn gained_life_this_turn(game: &Game, you: Seat, _source: ObjId) -> bool {
    game.player(you).life_gained > 0
}
