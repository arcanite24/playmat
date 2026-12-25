//! Powerstone Minefield: "Whenever a creature attacks or blocks, Powerstone Minefield deals 2 damage to it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "PowerstoneMinefield.PowerstoneMinefieldTriggeredAbility",
    "new OrTriggeredAbility(Zone.BATTLEFIELD, new DamageTargetEffect(2), new AttacksAllTriggeredAbility(null, false, StaticFilters.FILTER_PERMANENT_CREATURE, SetTargetPointer.PERMANENT, false, false), new BlocksAllTriggeredAbility(null, false, StaticFilters.FILTER_PERMANENT_CREATURE, SetTargetPointer.PERMANENT))",
    any_batch,
)];
