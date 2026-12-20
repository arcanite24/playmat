//! Horizon Stone: "If you would lose unspent mana, that mana becomes colorless instead."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::rule("HorizonStone.HorizonStoneEffect", Rule::ManaBecomes(becomes_colorless))];

/// Turns the controller's unspent mana colorless (index 5) instead of emptying.
fn becomes_colorless(game: &Game, cx: &StaticCx, seat: Seat) -> Option<usize> {
    (game.obj(cx.source).zone == Zone::Battlefield && seat == cx.controller).then_some(5)
}
