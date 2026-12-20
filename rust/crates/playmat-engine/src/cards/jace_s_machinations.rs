//! Jace's Machinations: "Until end of turn, you may activate loyalty abilities of Jace planeswalkers you control on
//! any player's turn any time you could cast an instant. Empower Jace 8."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::as_though("JacesMachinations.JacesMachinationsEffect", AsThough::ActivateAsInstant(jace_loyalty))];

/// Allows the controller to activate loyalty abilities of Jace permanents they control at instant speed.
fn jace_loyalty(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, index: usize) -> bool {
    let o = game.obj(id);
    seat == cx.controller
        && o.zone == Zone::Battlefield
        && o.controller == cx.controller
        && game.has_subtype(id, "Jace")
        && matches!(o.def.abilities.get(index), Some(AbilityDef::LoyaltyAbility { .. }))
}
