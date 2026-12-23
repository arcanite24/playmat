//! Samite Ministration: "Prevent all damage that would be dealt to you this turn by a source of your choice.
//! Whenever damage from a black or red source is prevented this way this turn, you gain that much life."
//! (`SamiteMinistrationEffect`)

use super::*;
use crate::card::Color;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "SamiteMinistration.SamiteMinistrationEffect",
    &[EventType::DamagePlayer],
    applies,
    replace,
)
.on_start(choose_source)];

fn applies(_game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    cx.preventable(ev, false)
        && ev.kind == EventType::DamagePlayer
        && ev.player == cx.controller
        && cx.targets.first().is_some_and(|(t, _)| Some(*t) == ev.source.map(Target::Obj))
}

fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let prevented = cx.prevent(ev, i32::MAX);
    if prevented > 0 {
        if let Some(src) = ev.source {
            let colors = game.colors(src);
            if colors.contains(&Color::B) || colors.contains(&Color::R) {
                gain_life(game, cx.controller, prevented);
            }
        }
    }
    false
}
