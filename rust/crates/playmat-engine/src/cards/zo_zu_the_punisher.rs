//! Zo-Zu the Punisher: "Whenever a land enters the battlefield, Zo-Zu the Punisher deals 2 damage to that land's
//! controller."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "ZoZuThePunisher.ZoZuThePunisherAbility",
    "new EntersBattlefieldAllTriggeredAbility(Zone.BATTLEFIELD, new DamageTargetEffect(2), StaticFilters.FILTER_LAND, false, SetTargetPointer.PLAYER)",
    any_batch,
)];
