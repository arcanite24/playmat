//! Tuvasa the Sunlit: "Whenever you cast your first enchantment spell each turn, draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "TuvasaTheSunlit.TuvasaTheSunlitTriggeredAbility",
    "new SpellCastControllerTriggeredAbility(new DrawCardSourceControllerEffect(1), StaticFilters.FILTER_SPELL_AN_ENCHANTMENT, false, SetTargetPointer.SPELL)",
    is_first_enchantment,
)];

fn is_first_enchantment(game: &Game, item: &StackItem) -> bool {
    let Some(Target::Obj(spell)) = item.targets.first().and_then(|ts| ts.first().copied()) else {
        return false;
    };
    let first = game
        .turn_watch
        .spells
        .iter()
        .find(|s| s.caster == item.controller && game.has_type(s.card, CardType::Enchantment));
    first.is_some_and(|s| s.card == spell)
}
