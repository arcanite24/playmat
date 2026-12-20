//! Iron Star: "Whenever a player casts a red spell, you may pay {1}. If you do, you gain 1 life."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "IronStar.IronStarAbility",
    "new SpellCastAllTriggeredAbility(new DoIfCostPaid(new GainLifeEffect(1), new GenericManaCost(1)), StaticFilters.FILTER_SPELL_A, false)",
    is_red_spell,
)];

/// `SPELL_CAST`: the spell cast (`item.cast_spell`) is red. Checked as it triggers only.
fn is_red_spell(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    item.cast_spell.is_some_and(|s| game.colors(s).contains(&Color::R))
}
