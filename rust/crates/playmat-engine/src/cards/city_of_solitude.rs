//! City of Solitude: "Players can cast spells and activate abilities only during their own turns."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::rule(
    "CityOfSolitude.CityOfSolitudeEffect",
    Rule::Several(&[Rule::CantCast(not_own_turn_cast), Rule::CantActivate(not_own_turn_activate)]),
)];

/// `CAST_SPELL` during another player's turn
fn not_own_turn_cast(game: &Game, _cx: &StaticCx, seat: Seat, _id: ObjId, _face: &CardDef) -> bool {
    game.active != Some(seat)
}

/// `ACTIVATE_ABILITY` during another player's turn (non-mana abilities checked by `Rule::CantActivate`)
fn not_own_turn_activate(game: &Game, _cx: &StaticCx, seat: Seat, _id: ObjId, _index: usize) -> bool {
    game.active != Some(seat)
}
