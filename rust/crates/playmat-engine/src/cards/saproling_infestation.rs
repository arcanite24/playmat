//! Saproling Infestation: "Whenever a player kicks a spell, you create a 1/1 green Saproling creature token."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "SaprolingInfestation.SaprolingInfestationTriggeredAbility",
    "new SpellCastAllTriggeredAbility(new CreateTokenEffect(new SaprolingToken()), StaticFilters.FILTER_SPELL_A, false)",
    is_kicked,
)];

/// Matches when the cast spell was kicked.
fn is_kicked(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    item.cast_spell.is_some_and(|s| game.obj(s).kicked)
}
