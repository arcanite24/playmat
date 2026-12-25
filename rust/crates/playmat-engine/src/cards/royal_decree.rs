//! Royal Decree: "Whenever a Swamp, Mountain, black permanent, or red permanent becomes tapped, Royal Decree deals
//! 1 damage to that permanent's controller."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "RoyalDecree.RoyalDecreeAbility",
    "new BecomesTappedTriggeredAbility(new DamageTargetEffect(1), false, filter, SetTargetPointer.PLAYER)",
    any_batch,
)];
