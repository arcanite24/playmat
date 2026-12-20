//! Shriekgeist: "Flying. Whenever Shriekgeist deals combat damage to a player, that player mills two cards."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "Shriekgeist.ShriekgeistTriggeredAbility",
    "new DealsCombatDamageToAPlayerTriggeredAbility(new MillCardsTargetEffect(2), false, true)",
    any_batch,
)];
