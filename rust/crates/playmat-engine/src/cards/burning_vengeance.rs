//! Burning Vengeance: "Whenever you cast a spell from your graveyard, Burning Vengeance deals 2 damage to any target."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "BurningVengeance.BurningVengeanceOnCastAbility",
    "new SpellCastControllerTriggeredAbility(new DamageTargetEffect(2), StaticFilters.FILTER_SPELL_A, false)",
    from_graveyard,
)];

/// `SPELL_CAST` by you from your graveyard (`event.getZone() == Zone.GRAVEYARD`). No intervening-if clause, so
/// returns `true` on resolution.
fn from_graveyard(game: &Game, t: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == t.card && r.ability == t.ability) {
        return true;
    }
    t.cast_spell
        .is_some_and(|spell| game.obj(spell).controller == t.controller && game.obj(spell).cast_from == Some(Zone::Graveyard))
}
