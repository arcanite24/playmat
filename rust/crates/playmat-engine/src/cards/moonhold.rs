//! Moonhold: "Target player can't play lands this turn if {R} was spent to cast this spell and can't cast creature
//! spells this turn if {W} was spent to cast this spell."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::rule("Moonhold.MoonholdEffect", Rule::CantPlayLands(cant_play_lands)),
    Handler::rule("Moonhold.MoonholdEffect2", Rule::CantCast(cant_cast_creature)),
];

fn cant_play_lands(_game: &Game, cx: &StaticCx, seat: Seat) -> bool {
    cx.target_player(0) == Some(seat)
}

fn cant_cast_creature(_game: &Game, cx: &StaticCx, seat: Seat, _id: ObjId, face: &CardDef) -> bool {
    cx.target_player(0) == Some(seat) && face.is(CardType::Creature)
}
