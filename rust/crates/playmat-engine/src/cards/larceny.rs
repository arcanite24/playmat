//! Larceny: "Whenever a creature you control deals combat damage to a player, that player discards a card."

use super::*;

/// `DAMAGED_PLAYER` by combat damage from a creature you control, pointing at the damaged player: the base trigger says
/// all of it.
pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "Larceny.LarcenyTriggeredAbility",
    "new DealsDamageToAPlayerAllTriggeredAbility(new DiscardTargetEffect(1), StaticFilters.FILTER_CONTROLLED_A_CREATURE, false, SetTargetPointer.PLAYER, true, true)",
    any_batch,
)];
