//! Rakish Heir: "Whenever a Vampire you control deals combat damage to a player, put a +1/+1 counter on it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "RakishHeir.RakishHeirTriggeredAbility",
    "new DealsDamageToAPlayerAllTriggeredAbility(new AddCountersTargetEffect(CounterType.P1P1.createInstance()), new FilterControlledPermanent(SubType.VAMPIRE), false, SetTargetPointer.PERMANENT, true)",
    any_batch,
)];
