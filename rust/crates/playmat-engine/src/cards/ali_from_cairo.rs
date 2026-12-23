//! Ali from Cairo: "Damage that would reduce your life total to less than 1 reduces it to 1 instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "AliFromCairo.AliFromCairoReplacementEffect",
    &[EventType::DamageCausesLifeLoss],
    applies,
    replace,
)];

/// Applies when damage would reduce the controller's positive life total below 1.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if ev.kind != EventType::DamageCausesLifeLoss || ev.player != cx.controller {
        return false;
    }
    if game.obj(cx.source).zone != Zone::Battlefield {
        return false;
    }
    let life = game.player(cx.controller).life;
    life > 0 && life - ev.amount < 1
}

/// Reduces the life loss caused by the damage so the controller stays at 1 life.
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let life = game.player(cx.controller).life;
    ev.amount = (life - 1).max(0);
    false
}
