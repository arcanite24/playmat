//! Suture Priest: "Whenever another creature you control enters, you may gain 1 life. Whenever a creature an opponent
//! controls enters, you may have that player lose 1 life."

use super::*;

/// The base trigger matches creatures entering under an opponent's control, optionally targeting that player.
pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "SuturePriest.SuturePriestSecondTriggeredAbility",
    "new EntersBattlefieldAllTriggeredAbility(Zone.BATTLEFIELD, new LoseLifeTargetEffect(1), StaticFilters.FILTER_OPPONENTS_PERMANENT_CREATURE, true, SetTargetPointer.PLAYER)",
    any_batch,
)];
