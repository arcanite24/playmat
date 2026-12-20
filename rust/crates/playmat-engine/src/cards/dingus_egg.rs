//! Dingus Egg: "Whenever a land is put into a graveyard from the battlefield, Dingus Egg deals 2 damage to that land's
//! controller."

use super::*;

/// `ZONE_CHANGE` from battlefield to graveyard of a land, pointing at that land's controller: the base trigger says all
/// of it.
pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "DingusEgg.DingusEggTriggeredAbility",
    "new DiesCreatureTriggeredAbility(Zone.BATTLEFIELD, new DamageTargetEffect(2), false, StaticFilters.FILTER_LAND, SetTargetPointer.PLAYER)",
    any_batch,
)];
