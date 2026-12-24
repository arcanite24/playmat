//! Phyrexian Unlife: "You don't lose the game for having 0 or less life. As long as you have 0 or less life,
//! all damage is dealt to you as though its source had infect."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "PhyrexianUnlife.PhyrexianUnlifeEffect",
    &[EventType::DamageCausesLifeLoss],
    applies,
    replace,
)];

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.kind == EventType::DamageCausesLifeLoss
        && ev.player == cx.controller
        && game.obj(cx.source).zone == Zone::Battlefield
        && game.player(cx.controller).life <= 0
}

fn replace(game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    if ev.amount > 0 {
        add_poison(game, ev.player, ev.amount);
    }
    true
}
