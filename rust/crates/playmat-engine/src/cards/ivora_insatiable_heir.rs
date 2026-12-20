//! Ivora, Insatiable Heir: "Trample. When Ivora, Insatiable Heir enters and whenever it deals combat damage to a
//! player, create a Blood token. Whenever you discard a card, put a +1/+1 counter on Ivora."

use super::*;

/// `ENTERS_THE_BATTLEFIELD` of this or `DAMAGED_PLAYER` by its combat damage: the two framework triggers in one.
pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "IvoraInsatiableHeir.IvoraInsatiableHeirTriggeredAbility",
    "new OrTriggeredAbility(Zone.BATTLEFIELD, new CreateTokenEffect(new BloodToken()), new EntersBattlefieldTriggeredAbility(null), new DealsCombatDamageToAPlayerTriggeredAbility(null, false))",
    any_batch,
)];
