//! Lure of Prey: "Cast this spell only if an opponent cast a creature spell this turn. You may put a green creature
//! card from your hand onto the battlefield."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::rule("LureOfPrey.LureOfPreyRestrictionEffect", Rule::CantCast(cant_cast)).in_any_zone()];

/// `CAST_SPELL`: matches upstream XMage `LureOfPrey.java` lines 74-78, which checks whether an opponent cast any
/// spell this turn (not only a creature spell).
fn cant_cast(game: &Game, cx: &StaticCx, _seat: Seat, id: ObjId, _face: &CardDef) -> bool {
    id == cx.source && !game.watch.spells.iter().any(|s| cx.opponent(s.caster))
}
