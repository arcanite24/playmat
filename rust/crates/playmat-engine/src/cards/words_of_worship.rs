//! Words of Worship: "{1}: The next time you would draw a card this turn, you gain 5 life instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "WordsOfWorship.WordsOfWorshipEffect",
    &[EventType::DrawCard],
    applies,
    replace,
)];

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    cx.left(game, 1) > 0 && ev.player == cx.controller
}

fn replace(game: &mut Game, cx: &StaticCx, _ev: &mut Event) -> bool {
    cx.set_left(game, 0);
    gain_life(game, cx.controller, 5);
    true
}
