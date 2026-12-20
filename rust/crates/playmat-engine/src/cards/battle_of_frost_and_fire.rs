//! Battle of Frost and Fire: Chapter III: "Whenever you cast a spell with mana value 5 or greater this turn, draw two
//! cards, then discard a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "BattleOfFrostAndFire.BattleOfFrostAndFireTriggeredAbility",
    "new SpellCastControllerTriggeredAbility(new DrawDiscardControllerEffect(2, 1), StaticFilters.FILTER_SPELL_A, false)",
    mv_five_or_more,
)];

/// `rules::spell_cast_triggers` records the cast spell's mana value (X included) in `item.x`.
fn mv_five_or_more(_: &Game, item: &StackItem) -> bool {
    item.x >= 5
}
