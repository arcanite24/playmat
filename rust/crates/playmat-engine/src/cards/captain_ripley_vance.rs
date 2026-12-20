//! Captain Ripley Vance: "Whenever you cast your third spell each turn, put a +1/+1 counter on Captain Ripley Vance,
//! then it deals damage equal to its power to any target."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "CaptainRipleyVance.CaptainRipleyVanceTriggeredAbility",
    "new SpellCastControllerTriggeredAbility(new AddCountersSourceEffect(CounterType.P1P1.createInstance()), StaticFilters.FILTER_SPELL_A, false)",
    third_spell_this_turn,
)];

/// `SpellsCastWatcher`: the spell is the third spell its controller cast this turn (the count already includes it
/// when cast triggers are checked); returns true on resolution so a fourth spell cast in response does not fizzle it.
fn third_spell_this_turn(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    game.player(item.controller).spells_cast == 3
}
