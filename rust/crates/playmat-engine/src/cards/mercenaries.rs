//! Mercenaries: "{3}: The next time Mercenaries would deal damage to you this turn, prevent that damage. Any player
//! may activate this ability."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "Mercenaries.MercenariesPreventDamageEffect",
    &[EventType::DamagePlayer],
    applies,
    replace,
)];

/// Next preventable damage from Mercenaries to the ability's activator.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    cx.preventable(ev, false)
        && ev.kind == EventType::DamagePlayer
        && cx.left(game, 1) > 0
        && ev.source == Some(cx.source)
        && ev.player == cx.controller
}

/// Prevents all of that damage and consumes the one-shot shield.
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    cx.prevent(ev, i32::MAX);
    cx.set_left(game, 0);
    false
}
