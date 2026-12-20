//! Dosan the Falling Leaf: "Players can cast spells only during their own turns."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::rule("DosanTheFallingLeaf.DosanTheFallingLeafEffect", Rule::CantCast(not_own_turn))];

/// `CAST_SPELL`: forbidden when the caster is not the active player.
fn not_own_turn(game: &Game, cx: &StaticCx, seat: Seat, _id: ObjId, _face: &CardDef) -> bool {
    game.obj(cx.source).zone == Zone::Battlefield && game.active != Some(seat)
}
