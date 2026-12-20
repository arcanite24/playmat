//! Ankh of Mishra: "Whenever a land enters the battlefield, Ankh of Mishra deals 2 damage to that land's controller."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "AnkhOfMishra.AnkhOfMishraAbility",
    "new EntersBattlefieldAllTriggeredAbility(Zone.BATTLEFIELD, new DamageTargetEffect(2), StaticFilters.FILTER_LAND, false, SetTargetPointer.PLAYER)",
    any_batch,
)];
