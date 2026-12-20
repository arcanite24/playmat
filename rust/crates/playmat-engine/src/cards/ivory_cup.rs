//! Ivory Cup: "Whenever a player casts a white spell, you may pay {1}. If you do, you gain 1 life."

use super::*;
use crate::card::Color;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "IvoryCup.IvoryCupAbility",
    "new SpellCastAllTriggeredAbility(new DoIfCostPaid(new GainLifeEffect(1), new GenericManaCost(1)), StaticFilters.FILTER_SPELL_A, false)",
    is_white_spell,
)];

/// Checks that the spell cast is white; returns true on resolution so there is no intervening-if recheck.
fn is_white_spell(game: &Game, t: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == t.card && r.ability == t.ability) {
        return true;
    }
    t.cast_spell.is_some_and(|s| game.colors(s).contains(&Color::W))
}
