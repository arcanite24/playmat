//! Daunting Defender: "If a source would deal damage to a Cleric creature you control, prevent 1 of that damage."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "DauntingDefender.DauntingDefenderEffect",
    &[EventType::DamagePermanent],
    applies,
    replace,
)
.args(&["int"])];

/// Preventable damage to a Cleric creature you control.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.target.is_some_and(|t| {
        game.obj(t).zone == Zone::Battlefield
            && game.obj(t).controller == cx.controller
            && game.has_type(t, CardType::Creature)
            && game.has_subtype(t, "Cleric")
    }) && cx.preventable(ev, false)
}

/// Prevents up to the configured amount of damage on each event (non-consumable).
fn replace(_game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let n = cx.arg_int(0).unwrap_or(1);
    cx.prevent(ev, n);
    false
}
