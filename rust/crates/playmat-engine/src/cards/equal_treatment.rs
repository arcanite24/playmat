//! Equal Treatment: "If any source would deal 1 or more damage to a creature or player this turn, it deals 2 damage
//! to that creature or player instead. Draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "EqualTreatment.EqualTreatmentEffect",
    &[EventType::DamagePlayer, EventType::DamagePermanent],
    applies,
    replace,
)];

/// Any damage event of 1 or more.
fn applies(_game: &Game, _cx: &StaticCx, ev: &Event) -> bool {
    ev.amount > 0
}

/// Sets the damage amount to 2.
fn replace(_game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    ev.amount = 2;
    false
}
