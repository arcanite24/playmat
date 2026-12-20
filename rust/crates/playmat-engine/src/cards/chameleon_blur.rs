//! Chameleon Blur: "Prevent all damage that creatures would deal to players this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "ChameleonBlur.ChameleonBlurEffect",
    &[EventType::DamagePlayer],
    applies,
    replace,
)];

/// Preventable positive damage to a player from a creature permanent on the battlefield.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    cx.preventable(ev, false)
        && ev.amount > 0
        && ev.source.is_some_and(|s| game.obj(s).zone == Zone::Battlefield && game.has_type(s, CardType::Creature))
}

fn replace(_game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    cx.prevent(ev, i32::MAX);
    false
}
