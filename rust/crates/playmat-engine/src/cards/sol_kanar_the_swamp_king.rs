//! Sol'kanar the Swamp King: "Swampwalk. Whenever a player casts a black spell, you gain 1 life."

use super::*;
use crate::card::Color;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "SolkanarTheSwampKing.SolkanarTheSwampKingAbility",
    "new SpellCastAllTriggeredAbility(new GainLifeEffect(1), StaticFilters.FILTER_SPELL_A, false)",
    is_black_spell,
)];

/// Checks that the spell cast is black; returns true on resolution so there is no intervening-if recheck.
fn is_black_spell(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    item.cast_spell.is_some_and(|s| game.colors(s).contains(&Color::B))
}
