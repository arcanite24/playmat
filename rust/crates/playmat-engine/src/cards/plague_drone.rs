//! Plague Drone: "Flying. Rot Fly - If an opponent would gain life, that player loses that much life instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "PlagueDrone.PlagueDroneReplacementEffect",
    &[EventType::GainLife],
    applies,
    replace,
)];

/// Matches any opponent gaining life.
fn applies(_game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    cx.opponent(ev.player)
}

/// `opponent.loseLife(event.getAmount(), game, source, false)`
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    lose_life_by(game, ev.player, ev.amount, Some(cx.source), false);
    true
}
