//! Imperial Cosmographer: "Vigilance. Whenever another creature you control leaves the battlefield without dying,
//! put two +1/+1 counters on this creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "ImperialCosmographer.ImperialCosmographerTriggeredAbility",
    "new ZoneChangeAllTriggeredAbility(Zone.BATTLEFIELD, Zone.BATTLEFIELD, null, new AddCountersSourceEffect(CounterType.P1P1.createInstance(2)), StaticFilters.FILTER_CONTROLLED_ANOTHER_CREATURE, \"\", false)",
    left_without_dying,
)];

/// `ZONE_CHANGE` from battlefield to any zone other than a graveyard.
fn left_without_dying(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    item.left.is_some_and(|id| game.obj(id).zone != Zone::Graveyard)
}
