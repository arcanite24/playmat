//! Angel of Grace: "When Angel of Grace enters the battlefield, until end of turn, damage that would reduce your
//! life total to less than 1 reduces it to 1 instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "AngelOfGrace.AngelOfGraceReplacementEffect",
    &[EventType::DamageCausesLifeLoss],
    applies,
    replace,
)];

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.player == cx.controller && game.player(cx.controller).life - ev.amount < 1
}

fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    ev.amount = (game.player(cx.controller).life - 1).max(0);
    false
}
