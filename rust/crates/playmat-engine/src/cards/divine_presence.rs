//! Divine Presence: "If a source would deal 4 or more damage to a permanent or player, that source deals 3 damage to
//! that permanent or player instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "DivinePresence.DivinePresenceEffect",
    &[EventType::DamagePlayer, EventType::DamagePermanent],
    applies,
    replace,
)];

/// Any damage event of 4 or more damage.
fn applies(_game: &Game, _cx: &StaticCx, ev: &Event) -> bool {
    ev.amount > 3
}

/// Reduce the damage dealt to 3.
fn replace(_game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    ev.amount = 3;
    false
}
