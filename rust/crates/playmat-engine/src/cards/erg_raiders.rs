//! Erg Raiders: "At the beginning of your end step, if Erg Raiders didn't attack this turn, it deals 2 damage to
//! you."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("ErgRaidersCondition", controlled_since_turn_start)];

fn controlled_since_turn_start(game: &Game, _you: Seat, source: ObjId) -> bool {
    !game.obj(source).sick
}
