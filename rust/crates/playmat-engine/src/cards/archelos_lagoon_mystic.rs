//! Archelos, Lagoon Mystic: "As long as Archelos, Lagoon Mystic is tapped, other permanents enter the battlefield
//! tapped. As long as Archelos, Lagoon Mystic is untapped, other permanents enter the battlefield untapped."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "ArchelosLagoonMystic.ArchelosLagoonMysticEffect",
    &[EventType::EntersBattlefield],
    applies,
    replace,
)
.args(&["bool"])];

/// Other permanents entering while Archelos is on the battlefield in the matching tapped state.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    let src = game.obj(cx.source);
    if src.zone != Zone::Battlefield || src.tapped != cx.arg_bool(0) {
        return false;
    }
    ev.target.is_some_and(|t| t != cx.source)
}

/// `target.setTapped(tapped)`
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    if let Some(target) = ev.target {
        game.obj_mut(target).tapped = cx.arg_bool(0);
    }
    false
}
