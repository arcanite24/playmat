//! Furnace of Rath: "If a source would deal damage to a permanent or player, it deals double that damage to that
//! permanent or player instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "FurnaceOfRath.FurnaceOfRathEffect",
    &[EventType::DamagePlayer, EventType::DamagePermanent],
    applies,
    replace,
)];

fn applies(_game: &Game, _cx: &StaticCx, _ev: &Event) -> bool {
    true
}

fn replace(_game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    ev.amount = ev.amount.saturating_mul(2);
    false
}
