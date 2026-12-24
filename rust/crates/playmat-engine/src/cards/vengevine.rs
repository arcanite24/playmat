//! Vengevine: "Haste. Whenever you cast a spell, if it's the second creature spell you cast this turn, you may
//! return Vengevine from your graveyard to the battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "Vengevine.VengevineAbility",
    "new SpellCastControllerTriggeredAbility(Zone.GRAVEYARD, new ReturnSourceFromGraveyardToBattlefieldEffect(), StaticFilters.FILTER_SPELL_A_CREATURE, true, SetTargetPointer.NONE)",
    second_creature_spell,
)];

/// `checkTrigger` only (no intervening-if recheck on resolution): triggers if the spell just cast is the second
/// creature spell `item.controller` has cast this turn.
fn second_creature_spell(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    game.watch.spells.iter().filter(|s| s.caster == item.controller && s.creature).count() == 2
}
