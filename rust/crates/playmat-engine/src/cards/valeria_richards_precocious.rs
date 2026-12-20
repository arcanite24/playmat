//! Valeria Richards, Precocious: "Noncreature spells you cast cost {1} less to cast. Whenever you cast your first
//! noncreature spell each turn, draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "ValeriaRichardsPrecocious.ValeriaRichardsPrecociousTriggeredAbility",
    "new SpellCastControllerTriggeredAbility(new DrawCardSourceControllerEffect(1), StaticFilters.FILTER_SPELL_NON_CREATURE, false)",
    first_noncreature_spell,
)];

/// Matches `ValeriaRichardsPrecociousTriggeredAbility.checkTrigger`: this is the first noncreature spell you cast this
/// turn. Checked as it triggers only.
fn first_noncreature_spell(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    game.player(item.controller).noncreature_cast == 1
}
