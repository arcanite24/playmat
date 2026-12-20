//! Abeyance: "Until end of turn, target player can't cast instant or sorcery spells, and that player can't activate
//! abilities that aren't mana abilities. Draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::rule(
    "Abeyance.AbeyanceEffect",
    Rule::Several(&[Rule::CantCast(cant_cast), Rule::CantActivate(cant_activate)]),
)];

/// `CAST_SPELL`: target player can't cast instant or sorcery spells this turn
fn cant_cast(_: &Game, cx: &StaticCx, seat: Seat, _: ObjId, face: &CardDef) -> bool {
    cx.target_player(0) == Some(seat) && face.types.iter().any(|t| matches!(t, CardType::Instant | CardType::Sorcery))
}

/// `ACTIVATE_ABILITY`: target player can't activate abilities that aren't mana abilities this turn
fn cant_activate(_: &Game, cx: &StaticCx, seat: Seat, _: ObjId, _: usize) -> bool {
    cx.target_player(0) == Some(seat)
}
