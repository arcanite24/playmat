//! Hyperion, Supreme Hero: "Flash. Flying. If a source would deal damage to you or a Hero you control, prevent all
//! but 1 of that damage."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "HyperionSupremeHero.HyperionSupremeHeroEffect",
    &[EventType::DamagePlayer, EventType::DamagePermanent],
    applies,
    replace,
)];

/// Preventable damage to you or a Hero permanent you control.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if !cx.preventable(ev, false) {
        return false;
    }
    match ev.kind {
        EventType::DamagePlayer => ev.player == cx.controller,
        EventType::DamagePermanent => ev.target.is_some_and(|t| {
            game.obj(t).zone == Zone::Battlefield
                && game.obj(t).controller == cx.controller
                && game.has_subtype(t, "Hero")
        }),
        _ => false,
    }
}

/// Prevent all but 1 of that damage when more than 1 would be dealt (not consumable).
fn replace(_game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    if ev.amount > 1 {
        let n = ev.amount - 1;
        cx.prevent(ev, n);
    }
    false
}
