//! Misers' Cage: "At the beginning of each opponent's upkeep, if that player has five or more cards in hand, Misers'
//! Cage deals 2 damage to that player."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "MisersCage.MisersCageTriggeredAbility",
    "new BeginningOfUpkeepTriggeredAbility(TargetController.OPPONENT, new DamageTargetEffect(2), false)",
    active_has_five_or_more,
)];

/// Intervening "if": the active player (the opponent whose upkeep it is) has five or more cards in hand.
fn active_has_five_or_more(game: &Game, _: &StackItem) -> bool {
    game.active.is_some_and(|p| game.player(p).hand.len() >= 5)
}
