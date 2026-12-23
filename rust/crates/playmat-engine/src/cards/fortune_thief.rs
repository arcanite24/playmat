//! Fortune Thief: "Damage that would reduce your life total to less than 1 reduces it to 1 instead. Morph {R}{R}"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "FortuneThief.FortuneThiefReplacementEffect",
    &[EventType::DamageCausesLifeLoss],
    applies,
    replace,
)];

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if game.obj(cx.source).zone != Zone::Battlefield || ev.player != cx.controller {
        return false;
    }
    let life = game.player(cx.controller).life;
    life > 0 && life - ev.amount < 1
}

fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let life = game.player(cx.controller).life;
    ev.amount = (life - 1).max(0);
    false
}
