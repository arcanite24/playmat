//! `BetorPredicate`: mana value less than or equal to the amount of life you lost this turn.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate("BetorPredicate", pred)];

fn pred(game: &Game, you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    (game.obj(id).def.mana_value() as i32) <= game.player(you).life_lost
}
