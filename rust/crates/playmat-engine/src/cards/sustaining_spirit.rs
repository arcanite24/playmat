//! Sustaining Spirit: "Cumulative upkeep {1}{W}. Damage that would reduce your life total to less than 1 reduces it to
//! 1 instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "SustainingSpirit.SustainingSpiritReplacementEffect",
    &[EventType::DamageCausesLifeLoss],
    applies,
    replace,
)];

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if ev.player != cx.controller || game.obj(cx.source).zone != Zone::Battlefield {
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
