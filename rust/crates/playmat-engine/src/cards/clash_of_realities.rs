//! Clash of Realities: "All Spirits have \"When this permanent enters the battlefield, you may have it deal 3 damage
//! to target non-Spirit creature.\" Non-Spirit creatures have \"When this creature enters the battlefield, you may
//! have it deal 3 damage to target Spirit creature.\""

use super::*;

/// `ClashOfRealitiesTriggeredAbility` extends `ZoneChangeTriggeredAbility` for entering the battlefield optionally;
/// the outer card adds the target filter and wraps it in `GainAbilityAllEffect`.
pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "ClashOfRealities.ClashOfRealitiesTriggeredAbility",
    "new EntersBattlefieldTriggeredAbility($0, true) /* $1 */",
    any_batch,
)];
