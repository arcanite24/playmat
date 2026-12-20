//! Nikya of the Old Ways: "You can't cast noncreature spells. Whenever you tap a land for mana, add one mana of any
//! type that land produced."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::rule("NikyaOfTheOldWays.NikyaOfTheOldWaysCantCastEffect", Rule::CantCast(cant_cast))];

/// `CAST_SPELL`: the controller can't cast a spell whose face isn't a creature.
fn cant_cast(_: &Game, cx: &StaticCx, seat: Seat, _: ObjId, face: &CardDef) -> bool {
    seat == cx.controller && !face.is(CardType::Creature)
}
