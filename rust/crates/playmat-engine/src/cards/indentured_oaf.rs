//! Indentured Oaf: "Prevent all damage that Indentured Oaf would deal to red creatures."

use super::*;
use crate::card::Color;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "IndenturedOaf.IndenturedOafPreventEffectEffect",
    &[EventType::DamagePermanent],
    applies,
    replace,
)
.args(&["duration"])];

/// Preventable damage that Indentured Oaf would deal to a red creature
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    cx.preventable(ev, false)
        && ev.kind == EventType::DamagePermanent
        && ev.source == Some(cx.source)
        && ev.target.is_some_and(|t| {
            game.obj(t).zone == Zone::Battlefield
                && game.has_type(t, CardType::Creature)
                && game.colors(t).contains(&Color::R)
        })
}

/// Prevents all of that damage
fn replace(_game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    cx.prevent(ev, i32::MAX);
    false
}
