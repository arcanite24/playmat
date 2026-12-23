//! Words of War: "{1}: The next time you would draw a card this turn, Words of War deals 2 damage to any target instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "WordsOfWar.WordsOfWarEffect",
    &[EventType::DrawCard],
    applies,
    replace,
)];

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.kind == EventType::DrawCard && ev.player == cx.controller && cx.left(game, 1) > 0
}

fn replace(game: &mut Game, cx: &StaticCx, _ev: &mut Event) -> bool {
    let Some((target, zcc)) = cx.targets.first().copied() else {
        return false;
    };
    let still_valid = match target {
        Target::Player(p) => p < game.seats() && !game.player(p).lost,
        Target::Obj(o) => game.obj(o).zcc == zcc && game.obj(o).zone == Zone::Battlefield,
    };
    if !still_valid {
        return false;
    }
    cx.set_left(game, 0);
    deal_damage(game, cx.source, target, 2, false);
    true
}
