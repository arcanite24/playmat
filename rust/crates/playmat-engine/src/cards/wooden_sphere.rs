//! Wooden Sphere: "Whenever a player casts a green spell, you may pay {1}. If you do, you gain 1 life."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "WoodenSphere.WoodenSphereAbility",
    "new SpellCastAllTriggeredAbility(new DoIfCostPaid(new GainLifeEffect(1), new GenericManaCost(1)), StaticFilters.FILTER_SPELL_A, false)",
    is_green_spell,
)];

/// Matches `WoodenSphereAbility.checkTrigger`: the spell cast is green. Checked as it triggers only, since it is not
/// an intervening "if".
fn is_green_spell(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    item.cast_spell.is_some_and(|s| game.colors(s).contains(&Color::G))
}
