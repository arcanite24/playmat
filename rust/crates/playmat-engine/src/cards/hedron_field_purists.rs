//! Hedron-Field Purists: "Level up {2}{W}. LEVEL 1-4: 1/4, If a source would deal damage to you or a creature you control, prevent 1 of that damage. LEVEL 5+: 2/5, If a source would deal damage to you or a creature you control, prevent 2 of that damage."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "HedronFieldPurists.HedronFieldPuristsEffect",
    &[EventType::DamagePlayer, EventType::DamagePermanent],
    applies,
    replace,
)
.args(&["int"])];

/// Preventable damage to you or a creature you control.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if !cx.preventable(ev, false) {
        return false;
    }
    match ev.kind {
        EventType::DamagePlayer => ev.player == cx.controller,
        EventType::DamagePermanent => ev.target.is_some_and(|t| {
            game.obj(t).zone == Zone::Battlefield
                && game.has_type(t, CardType::Creature)
                && game.obj(t).controller == cx.controller
        }),
        _ => false,
    }
}

/// Prevents up to the configured amount of damage (not consumable).
fn replace(_game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    if let Some(n) = cx.arg_int(0) {
        cx.prevent(ev, n);
    }
    false
}
