//! Phial of Galadriel: "If you would draw a card while you have no cards in hand, draw two cards instead. If you would
//! gain life while you have 5 or less life, you gain twice that much life instead. {T}: Add one mana of any color."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "PhialOfGaladriel.PhialOfGaladrielDrawEffect",
    &[EventType::DrawCard],
    applies,
    replace,
)];

/// You would draw a card while you have no cards in hand.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.player == cx.controller && game.player(ev.player).hand.is_empty()
}

/// Draws two cards instead (with this replacement marked as already applied).
fn replace(game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    draw_applied(game, ev.player, 2, &ev.applied);
    true
}
