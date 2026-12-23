//! Archon of Coronation: "As long as you're the monarch, damage doesn't cause you to lose life."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "ArchonOfCoronation.ArchonOfCoronationEffect",
    &[EventType::DamageCausesLifeLoss],
    applies,
    replace,
)];

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.player == cx.controller && game.monarch == Some(cx.controller)
}

fn replace(_game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    ev.amount = 0;
    false
}
