//! Imperial Hovertank: "Whenever a Trooper creature you control attacks, defending player loses 1 life and you gain 1
//! life."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "ImperialHovertank.ImperialHovertankTriggeredAbility",
    "new AttacksAllTriggeredAbility(new LoseLifeTargetEffect(1), false, new FilterControlledCreaturePermanent(SubType.TROOPER, \"Trooper creature you control\"), SetTargetPointer.PLAYER, false)",
    any_batch,
)];
