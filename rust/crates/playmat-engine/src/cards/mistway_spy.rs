//! Mistway Spy: "Flying. Disguise {1}{U}. When Mistway Spy is turned face up, until end of turn, whenever a
//! creature you control deals combat damage to a player, investigate."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "MistwaySpy.MistwaySpyTriggeredAbility",
    "new DealsDamageToAPlayerAllTriggeredAbility(new InvestigateEffect(), StaticFilters.FILTER_CONTROLLED_CREATURE, false, SetTargetPointer.NONE, true)",
    any_batch,
)];
