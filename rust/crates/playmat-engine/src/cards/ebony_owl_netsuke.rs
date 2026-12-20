//! Ebony Owl Netsuke: "At the beginning of each opponent's upkeep, if that player has seven or more cards in hand,
//! Ebony Owl Netsuke deals 4 damage to that player."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "EbonyOwlNetsuke.EbonyOwlNetsukeTriggeredAbility",
    "new BeginningOfUpkeepTriggeredAbility(TargetController.OPPONENT, new DamageTargetEffect(4), false)",
    seven_or_more_in_hand,
)];

/// Intervening "if": checked both when triggering and when resolving against the active opponent's hand size.
fn seven_or_more_in_hand(game: &Game, item: &StackItem) -> bool {
    game.active.is_some_and(|p| p != item.controller && game.player(p).hand.len() >= 7)
}
