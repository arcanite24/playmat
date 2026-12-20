//! Aether Storm: "Creature spells can't be cast. Pay 4 life: Destroy Aether Storm. It can't be regenerated. Any player
//! may activate this ability."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::rule("AetherStorm.AetherStormReplacementEffect", Rule::CantCast(cant_cast))];

/// Stops any player from casting creature spells while Aether Storm is on the battlefield.
fn cant_cast(game: &Game, cx: &StaticCx, _seat: Seat, _id: ObjId, face: &CardDef) -> bool {
    game.obj(cx.source).zone == Zone::Battlefield && face.is(CardType::Creature)
}
