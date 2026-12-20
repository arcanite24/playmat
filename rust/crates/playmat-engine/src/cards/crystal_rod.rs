//! Crystal Rod: "Whenever a player casts a blue spell, you may pay {1}. If you do, you gain 1 life."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "CrystalRod.CrystalRodAbility",
    "new SpellCastAllTriggeredAbility(new DoIfCostPaid(new GainLifeEffect(1), new GenericManaCost(1)), StaticFilters.FILTER_SPELL_A, false)",
    blue_spell,
)];

/// `checkTrigger`: the spell cast is blue. Returns true on resolution because this is not an intervening "if" and the
/// spell may have already left the stack.
fn blue_spell(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    item.cast_spell.is_some_and(|s| game.colors(s).contains(&Color::U))
}
