//! Jaya's Phoenix: "Flying, haste. Whenever Jaya's Phoenix deals combat damage to a player or planeswalker, copy the
//! next loyalty ability you activate this turn when you activate it. You may choose new targets for the copy. Whenever
//! you cast a planeswalker spell, you may return Jaya's Phoenix from your graveyard to the battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "JayasPhoenix.JayasPhoenixTriggeredAbility",
    "new ActivatePlaneswalkerLoyaltyAbilityTriggeredAbility(new CopyTargetStackObjectEffect(), SetTargetPointer.SPELL)",
    any_batch,
)];
