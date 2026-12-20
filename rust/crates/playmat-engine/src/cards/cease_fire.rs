//! Cease-Fire: "Target player can't cast creature spells this turn. Draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::rule("CeaseFire.CeaseFireEffect", Rule::CantCast(cant_cast))];

/// Stops the targeted player from casting creature spells for the duration of the resolved effect.
fn cant_cast(_game: &Game, cx: &StaticCx, seat: Seat, _id: ObjId, face: &CardDef) -> bool {
    cx.target_player(0) == Some(seat) && face.is(CardType::Creature)
}
