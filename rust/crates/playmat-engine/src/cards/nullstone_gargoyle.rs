//! Nullstone Gargoyle: "Flying. Whenever the first noncreature spell of a turn is cast, counter that spell."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "NullstoneGargoyle.NullstoneGargoyleTriggeredAbility",
    "new SpellCastAllTriggeredAbility(new CounterTargetEffect(), StaticFilters.FILTER_SPELL_A_NON_CREATURE, false, SetTargetPointer.SPELL)",
    first_noncreature_of_turn,
)];

/// `checkTrigger` only (no intervening-if recheck on resolution): this is the first noncreature spell cast this turn
/// across all players (`SpellsCastWatcher.getNumberOfNonCreatureSpells() == 1`).
fn first_noncreature_of_turn(game: &Game, t: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == t.card && r.ability == t.ability) {
        return true;
    }
    game.players.iter().map(|p| p.noncreature_cast).sum::<u32>() == 1
}
