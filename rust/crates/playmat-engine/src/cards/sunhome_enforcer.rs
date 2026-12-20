//! Sunhome Enforcer: "Whenever Sunhome Enforcer deals combat damage, you gain that much life. {1}{R}: Sunhome Enforcer
//! gets +1/+0 until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "SunhomeEnforcer.SunhomeEnforcerTriggeredAbility",
    "new DealsCombatDamageTriggeredAbility(new GainLifeEffect(SavedDamageValue.MUCH), false)",
    any_batch,
)];
