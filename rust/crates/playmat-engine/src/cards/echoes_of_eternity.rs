//! Echoes of Eternity: "If a triggered ability of a colorless spell you control or another colorless permanent you control triggers, that ability triggers an additional time. Whenever you cast a colorless spell, copy it. You may choose new targets for the copy."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "EchoesOfEternity.EchoesOfEternityEffect",
    &[EventType::NumberOfTriggers],
    applies,
    replace,
)];

/// `NUMBER_OF_TRIGGERS` for a colorless spell you control or another colorless permanent you control.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if ev.player != cx.controller {
        return false;
    }
    let Some(src) = ev.source else { return false };
    let o = game.obj(src);
    if (o.zone == Zone::Battlefield || game.lookback.contains(&src))
        && src != cx.source
        && game.colors(src).is_empty()
    {
        return true;
    }
    o.zone == Zone::Stack
        && game.stack.iter().any(|i| i.card == src && i.ability.is_none() && i.delayed.is_none())
        && game.colors(src).is_empty()
}

/// Adds one additional trigger (`CardUtil.overflowInc(amount, 1)`).
fn replace(_game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    ev.amount = ev.amount.saturating_add(1);
    false
}
