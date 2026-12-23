//! Gaddock Teeg: "Noncreature spells with mana value 4 or greater can't be cast. Noncreature spells with {X} in their
//! mana costs can't be cast."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::rule("GaddockTeeg.GaddockTeegReplacementEffect4", Rule::CantCast(cant_cast_4_or_more)),
    Handler::rule("GaddockTeeg.GaddockTeegReplacementEffectX", Rule::CantCast(cant_cast_x)),
];

fn cant_cast_4_or_more(_game: &Game, _cx: &StaticCx, _seat: Seat, _id: ObjId, face: &CardDef) -> bool {
    !face.is(CardType::Creature) && face.mana_value() >= 4
}

fn cant_cast_x(_game: &Game, _cx: &StaticCx, _seat: Seat, _id: ObjId, face: &CardDef) -> bool {
    !face.is(CardType::Creature) && face.cost.text.contains('X')
}
