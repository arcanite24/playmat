//! Goblin Furrier: "Prevent all damage that Goblin Furrier would deal to snow creatures."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "GoblinFurrier.GoblinFurrierPreventEffectEffect",
    &[EventType::DamagePermanent],
    applies,
    replace,
)
.args(&["duration"])];

/// Preventable damage from Goblin Furrier to a snow creature on the battlefield.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if !cx.preventable(ev, false) || ev.kind != EventType::DamagePermanent || ev.source != Some(cx.source) {
        return false;
    }
    let Some(target) = ev.target else { return false };
    game.obj(target).zone == Zone::Battlefield && game.is_snow(target) && game.has_type(target, CardType::Creature)
}

/// Prevents all of that damage.
fn replace(_game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    cx.prevent(ev, i32::MAX);
    false
}
