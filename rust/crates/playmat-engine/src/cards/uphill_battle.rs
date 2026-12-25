//! Uphill Battle: "Creatures played by your opponents enter the battlefield tapped."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "UphillBattle.UphillBattleTapEffect",
    &[EventType::EntersBattlefield],
    applies,
    replace,
)];

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if ev.kind != EventType::EntersBattlefield || ev.player == cx.controller {
        return false;
    }
    let Some(id) = ev.target else {
        return false;
    };
    let o = game.obj(id);
    o.cast && game.has_type(id, CardType::Creature)
}

fn replace(game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    if let Some(id) = ev.target {
        game.obj_mut(id).tapped = true;
    }
    false
}
