//! Worship: "If you control a creature, damage that would reduce your life total to less than 1 reduces it to 1
//! instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "Worship.WorshipReplacementEffect",
    &[EventType::DamageCausesLifeLoss],
    applies,
    replace,
)];

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if ev.player != cx.controller {
        return false;
    }
    let life = game.player(cx.controller).life;
    if life - ev.amount >= 1 {
        return false;
    }
    game.battlefield
        .iter()
        .any(|&o| game.obj(o).controller == cx.controller && game.has_type(o, CardType::Creature))
}

fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let life = game.player(cx.controller).life;
    ev.amount = (life - 1).max(0);
    false
}
