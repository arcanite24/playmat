//! Azorius Aethermage: "Whenever a permanent is returned to your hand, you may pay {1}. If you do, draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "AzoriusAethermage.AzoriusAEthermageAbility",
    "new ZoneChangeAllTriggeredAbility(Zone.BATTLEFIELD, Zone.BATTLEFIELD, Zone.HAND, $0, StaticFilters.FILTER_PERMANENT, \"Whenever a permanent is returned to your hand, \", false)",
    returned_to_your_hand,
)];

/// Matches Oracle text: any permanent returned to your hand (not just creatures as in the older Java filter).
fn returned_to_your_hand(game: &Game, item: &StackItem) -> bool {
    if game
        .resolving_item
        .as_ref()
        .is_some_and(|r| r.card == item.card && r.ability == item.ability && r.from_delayed == item.from_delayed)
    {
        return true;
    }
    item.left.is_some_and(|id| game.obj(id).owner == item.controller)
}
