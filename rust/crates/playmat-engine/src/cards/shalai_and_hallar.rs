//! Shalai and Hallar: "Flying, vigilance. Whenever one or more +1/+1 counters are put on a creature you control,
//! Shalai and Hallar deals that much damage to target opponent."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "ShalaiAndHallar.ShalaiAndHallarTriggeredAbility",
    "new CountersAddedAllTriggeredAbility(new DamageTargetEffect(SavedDamageValue.MUCH), CounterType.P1P1, StaticFilters.FILTER_CONTROLLED_CREATURE, TargetController.ANY, false)",
    one_or_more_counters,
)];

/// `COUNTERS_ADDED` of one or more +1/+1 counters on a creature you control (`t.x` holds the count added)
fn one_or_more_counters(_game: &Game, t: &StackItem) -> bool {
    t.x > 0
}
