//! Village Cannibals: "Whenever another Human creature dies, put a +1/+1 counter on Village Cannibals."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "VillageCannibals.VillageCannibalsTriggeredAbility",
    "new DiesCreatureTriggeredAbility(new AddCountersSourceEffect(CounterType.P1P1.createInstance()), false, StaticFilters.FILTER_PERMANENT_CREATURE)",
    another_human,
)];

/// `ZONE_CHANGE` dies event for another Human creature, checking last known information if present. Checked as it
/// triggers only.
fn another_human(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    let Some((died, _)) = item.died else { return false };
    if died == item.card {
        return false;
    }
    let o = game.obj(died);
    o.lki_def
        .as_ref()
        .map_or_else(|| game.has_subtype(died, "Human"), |d| d.all_creature_types || d.subtypes.iter().any(|s| s == "Human"))
}
