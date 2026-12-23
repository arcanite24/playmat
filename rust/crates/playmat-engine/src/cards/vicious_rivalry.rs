//! Vicious Rivalry: "As an additional cost to cast this spell, pay X life. Destroy all artifacts and creatures
//! with mana value X or less."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate("ViciousRivalry.ViciousRivalryPredicate", mv_le_x)];

fn mv_le_x(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let x = game.resolving_item.as_ref().map_or(0, |i| i.x);
    game.obj(id).def.mana_value() as i32 <= x
}
