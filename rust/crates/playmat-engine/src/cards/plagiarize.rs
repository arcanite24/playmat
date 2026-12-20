//! Plagiarize: "Until end of turn, if target player would draw a card, instead that player skips that draw and you draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "Plagiarize.PlagiarizeEffect",
    &[EventType::DrawCard],
    applies,
    replace,
)];

/// `DRAW_CARD` by the targeted player.
fn applies(_game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    cx.target_player(0) == Some(ev.player)
}

/// You draw a card instead, keeping `ev.applied` so targeting yourself cannot loop.
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    draw_applied(game, cx.controller, 1, &ev.applied);
    true
}
