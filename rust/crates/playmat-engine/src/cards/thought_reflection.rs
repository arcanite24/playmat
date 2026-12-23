//! Thought Reflection: "If you would draw a card, draw two cards instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "ThoughtReflection.ThoughtReflectionReplacementEffect",
    &[EventType::DrawCard],
    applies,
    replace,
)];

/// Applies whenever the controller would draw a card.
fn applies(_game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.player == cx.controller
}

/// Replaces the draw with drawing two cards, keeping `ev.applied` so this replacement does not loop.
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    draw_applied(game, cx.controller, 2, &ev.applied);
    true
}
