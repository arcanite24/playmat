//! Blood Seeker: "Whenever a creature enters the battlefield under an opponent's control, you may have that player
//! lose 1 life."

use super::*;

/// The base trigger matches creatures entering under an opponent's control, optionally targeting that player.
pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "BloodSeeker.BloodSeekerTriggeredAbility",
    "new EntersBattlefieldAllTriggeredAbility(Zone.BATTLEFIELD, new LoseLifeTargetEffect(1), StaticFilters.FILTER_OPPONENTS_PERMANENT_CREATURE, true, SetTargetPointer.PLAYER)",
    any_batch,
)];
