//! Pyrostatic Pillar: "Whenever a player casts a spell with mana value 3 or less, Pyrostatic Pillar deals 2 damage to
//! that player."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "PyrostaticPillar.PyrostaticPillarTriggeredAbility",
    "new SpellCastAllTriggeredAbility(new DamageTargetEffect(2), StaticFilters.FILTER_SPELL_A, false, SetTargetPointer.PLAYER)",
    mana_value_three_or_less,
)];

/// `SPELL_CAST` (any player) where the spell cast has mana value 3 or less (`t.x` is the spell's mana value when cast)
fn mana_value_three_or_less(_game: &Game, t: &StackItem) -> bool {
    t.cast_spell.is_some() && t.x <= 3
}
