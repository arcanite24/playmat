//! Luminesce: "Prevent all damage that black sources and red sources would deal this turn."

use super::*;
use crate::card::Color;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "Luminesce.LuminescePreventionEffect",
    &[EventType::DamagePlayer, EventType::DamagePermanent],
    applies,
    replace,
)];

/// Preventable damage from a black or red source.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if !cx.preventable(ev, false) {
        return false;
    }
    let Some(s) = ev.source else { return false };
    let colors = game.colors(s);
    colors.contains(&Color::B) || colors.contains(&Color::R)
}

/// Prevents all of that damage.
fn replace(_game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    cx.prevent(ev, i32::MAX);
    false
}
