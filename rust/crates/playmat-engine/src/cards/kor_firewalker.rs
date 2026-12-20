//! Kor Firewalker: "Protection from red. Whenever a player casts a red spell, you may gain 1 life."

use super::*;
use crate::card::Color;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "KorFirewalker.KorFirewalkerAbility",
    "new SpellCastAllTriggeredAbility(new GainLifeEffect(1), StaticFilters.FILTER_SPELL_A, true)",
    is_red_spell,
)];

/// Checks that the spell cast is red; returns true on resolution so there is no intervening-if recheck.
fn is_red_spell(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    item.cast_spell.is_some_and(|s| game.colors(s).contains(&Color::R))
}
