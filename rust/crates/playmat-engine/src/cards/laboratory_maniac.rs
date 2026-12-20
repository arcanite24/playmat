//! Laboratory Maniac: "If you would draw a card while your library has no cards in it, you win the game instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "LaboratoryManiac.LaboratoryManiacEffect",
    &[EventType::DrawCard],
    applies,
    replace,
)];

/// `DRAW_CARD` by you while you haven't lost and your library is empty.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.player == cx.controller && !game.player(ev.player).lost && game.player(ev.player).library.is_empty()
}

/// You win the game instead of drawing.
fn replace(game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    win_game(game, ev.player);
    true
}
