//! Tidal Influence: "Cast this spell only if no permanents named Tidal Influence are on the battlefield. Tidal
//! Influence enters the battlefield with a tide counter on it. At the beginning of your upkeep, put a tide counter on
//! Tidal Influence. As long as there is exactly one tide counter on Tidal Influence, all blue creatures get -2/-0. As
//! long as there are exactly three tide counters on Tidal Influence, all blue creatures get +2/+0. Whenever there are
//! four or more tide counters on Tidal Influence, remove all tide counters from it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "TidalInfluence.TidalInfluenceTriggeredAbility",
    "new ControlsPermanentsControllerTriggeredAbility(StaticFilters.FILTER_CONTROLLED_CREATURE, ComparisonType.OR_GREATER, 0, new RemoveAllCountersSourceEffect(CounterType.TIDE))",
    four_or_more_tide,
)];

/// State trigger: fires when Tidal Influence is on the battlefield with four or more tide counters.
/// Returns true on resolution (CR 603.8 state triggers have no intervening-if clause).
fn four_or_more_tide(game: &Game, t: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == t.card && r.ability == t.ability) {
        return true;
    }
    let o = game.obj(t.card);
    o.zone == Zone::Battlefield && o.counter("tide") >= 4
}
