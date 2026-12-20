//! Permission Denied: "Counter target noncreature spell. Your opponents can't cast noncreature spells this turn."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::rule("PermissionDenied.PermissionDeniedOpponentEffect", Rule::CantCast(noncreature))];

/// `CAST_SPELL`: opponents can't cast noncreature spells this turn.
fn noncreature(_game: &Game, cx: &StaticCx, seat: Seat, _id: ObjId, face: &CardDef) -> bool {
    cx.opponent(seat) && !face.is(CardType::Creature)
}
