//! Rain of Gore: "If a spell or ability would cause its controller to gain life, that player loses that much life
//! instead."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::replacement("RainOfGore.RainOfGoreEffect", &[EventType::GainLife], applies, replace)];

/// Matches life gain while the top/resolving spell or ability is controlled by the player gaining life.
fn applies(game: &Game, _cx: &StaticCx, ev: &Event) -> bool {
    game.resolving_item.as_ref().or_else(|| game.stack.last()).is_some_and(|item| item.controller == ev.player)
}

/// Replaces the life gain with losing that much life.
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    lose_life_by(game, ev.player, ev.amount, Some(cx.source), false);
    true
}
