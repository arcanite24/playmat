//! Overblaze: "Each time target permanent would deal damage to a creature or player this turn, it deals double that damage to that creature or player instead. Splice onto Arcane {2}{R}{R}."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "Overblaze.OverblazeEffect",
    &[EventType::DamagePermanent, EventType::DamagePlayer],
    applies,
    replace,
)];

/// Damage whose source is the targeted permanent.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.source.is_some_and(|s| Some(s) == cx.target_obj(game, 0))
}

/// Doubles the damage (`CardUtil.overflowMultiply(amount, 2)`).
fn replace(_game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    ev.amount = ev.amount.saturating_mul(2);
    false
}
