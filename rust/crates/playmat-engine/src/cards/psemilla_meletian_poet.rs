//! Psemilla, Meletian Poet: "Whenever you cast your first enchantment spell each turn, create a 2/2 white Nymph
//! enchantment creature token. At the beginning of each combat, if you control five or more enchantments, Psemilla,
//! Meletian Poet gets +4/+4 and gains lifelink until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "PsemillaMeletianPoet.PsemillaMeletianPoetTriggeredAbility",
    "new SpellCastControllerTriggeredAbility(new CreateTokenEffect(new NymphToken()), StaticFilters.FILTER_SPELL_AN_ENCHANTMENT, false)",
    first_enchantment_this_turn,
)];

/// `SpellsCastWatcher`: the spell this trigger saw is the first enchantment spell you cast this turn.
fn first_enchantment_this_turn(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    let Some(spell) = item.cast_spell else { return false };
    game.watch
        .spells
        .iter()
        .find(|s| s.caster == item.controller && game.obj(s.card).is(CardType::Enchantment))
        .map(|s| s.card)
        == Some(spell)
}
