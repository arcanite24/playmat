//! Savage Firecat: "Trample. Savage Firecat enters the battlefield with seven +1/+1 counters on it. Whenever you tap
//! a land for mana, remove a +1/+1 counter from Savage Firecat."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "SavageFirecat.SavageFirecatTriggeredAbility",
    "new TapForManaAllTriggeredAbility(new RemoveCounterSourceEffect(CounterType.P1P1.createInstance()), StaticFilters.FILTER_CONTROLLED_PERMANENT_LAND, SetTargetPointer.NONE)",
    any_batch,
)];
