//! Ever-Watching Threshold: "Whenever an opponent attacks you and/or a planeswalker you control with one or more
//! creatures, draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "EverWatchingThreshold.EverWatchingThresholdTriggeredAbility",
    "new AureliaTheLawAboveTriggeredAbility(new DrawCardSourceControllerEffect(1), 1)",
    opponent_attacks_you,
)];

/// `DECLARED_ATTACKERS` where an opponent attacks you or a planeswalker you control. Returns true on resolution
/// because this is not an intervening "if".
fn opponent_attacks_you(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    let you = item.controller;
    game.active.is_some_and(|a| a != you) && attackers(game).iter().any(|a| game.obj(*a).attacking == Some(you))
}
