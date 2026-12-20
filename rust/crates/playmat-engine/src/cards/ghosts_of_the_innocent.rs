//! Ghosts of the Innocent: "If a source would deal damage to a creature or player, it deals half that damage, rounded
//! down, to that creature or player instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "GhostsOfTheInnocent.GhostsOfTheInnocentPreventDamageEffect",
    &[EventType::DamagePlayer, EventType::DamagePermanent],
    applies,
    replace,
)];

/// Any preventable damage event of 1 or more.
fn applies(_game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.amount > 0 && cx.preventable(ev, false)
}

/// Prevents half of the damage rounded up, leaving half rounded down.
fn replace(_game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let prevent_amount = ev.amount.saturating_add(1) / 2;
    cx.prevent(ev, prevent_amount);
    false
}
