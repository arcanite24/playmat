//! Aether Sting: "Whenever an opponent casts a creature spell, Aether Sting deals 1 damage to that player."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "AetherSting.AetherStingTriggeredAbility",
    "new SpellCastOpponentTriggeredAbility(Zone.BATTLEFIELD, new DamageTargetEffect(1), StaticFilters.FILTER_SPELL_A_CREATURE, false, SetTargetPointer.PLAYER)",
    any_batch,
)];
