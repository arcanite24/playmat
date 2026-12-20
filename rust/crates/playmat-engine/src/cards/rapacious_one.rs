//! Rapacious One: "Trample. Whenever Rapacious One deals combat damage to a player, create that many 0/1 colorless
//! Eldrazi Spawn creature tokens. They have \"Sacrifice this creature: Add {C}.\""

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "RapaciousOne.RapaciousOneTriggeredAbility",
    "new DealsCombatDamageToAPlayerTriggeredAbility(new CreateTokenEffect(new EldraziSpawnToken(), SavedDamageValue.MANY), false, false)",
    any_batch,
)];
