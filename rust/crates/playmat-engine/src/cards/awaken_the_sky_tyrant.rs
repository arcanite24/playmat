//! Awaken the Sky Tyrant: "When a source an opponent controls deals damage to you, sacrifice Awaken the Sky Tyrant.
//! If you do, create a 5/5 red Dragon creature token with flying."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "AwakenTheSkyTyrant.AwakenTheSkyTyrantTriggeredAbility",
    "new SourceDealsDamageToYouTriggeredAbility(new DoIfCostPaid(new CreateTokenEffect(new Dragon55Token(), 1), new SacrificeSourceCost(), null, false), false)",
    any_batch,
)];
