//! Dragonborn Champion: "Trample. Whenever a source you control deals 5 or more damage to a player, draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "DragonbornChampion.DragonbornChampionTriggeredAbility",
    "new DamagedPlayerTriggeredAbility(new DrawCardSourceControllerEffect(1))",
    five_or_more_from_your_source,
)];

/// `DAMAGED_PLAYER` where the damaging source is controlled by you and dealt 5 or more damage.
fn five_or_more_from_your_source(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    item.x >= 5 && item.entering.is_some_and(|src| game.obj(src).controller == item.controller)
}
