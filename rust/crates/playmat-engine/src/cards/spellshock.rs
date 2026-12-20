//! Spellshock: "Whenever a player casts a spell, Spellshock deals 2 damage to that player."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "Spellshock.SpellshockTriggeredAbility",
    "new SpellCastAllTriggeredAbility(new DamageTargetEffect(2), StaticFilters.FILTER_SPELL_A, false, SetTargetPointer.PLAYER)",
    any_batch,
)];
