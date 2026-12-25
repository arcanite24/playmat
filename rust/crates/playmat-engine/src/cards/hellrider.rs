//! Hellrider: "Whenever a creature you control attacks, Hellrider deals 1 damage to the player or planeswalker it's
//! attacking."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "Hellrider.HellriderTriggeredAbility",
    "new AttacksAllTriggeredAbility(new DamageTargetEffect(1), false, StaticFilters.FILTER_CONTROLLED_CREATURE, SetTargetPointer.PLAYER, false)",
    any_batch,
)];
