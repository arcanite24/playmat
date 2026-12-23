//! Sphere of Purity: "If an artifact would deal damage to you, prevent 1 of that damage."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "SphereOfPurity.SphereOfPurityEffect",
    &[EventType::DamagePlayer],
    applies,
    replace,
)];

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if ev.player != cx.controller || !cx.preventable(ev, false) {
        return false;
    }
    let Some(src) = ev.source else { return false };
    game.has_type(src, CardType::Artifact)
}

fn replace(_game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    cx.prevent(ev, 1);
    false
}
