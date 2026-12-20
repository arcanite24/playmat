//! Kraken's Eye: "Whenever a player casts a blue spell, you may gain 1 life."

use super::*;
use crate::card::Color;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "KrakensEye.KrakensEyeAbility",
    "new SpellCastAllTriggeredAbility(new GainLifeEffect(1), StaticFilters.FILTER_SPELL_A, true)",
    is_blue_spell,
)];

/// `SPELL_CAST` of a blue spell (checked when triggered; remains valid on resolution).
fn is_blue_spell(game: &Game, t: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == t.card && r.ability == t.ability) {
        return true;
    }
    t.cast_spell.is_some_and(|spell| game.colors(spell).contains(&Color::U))
}
