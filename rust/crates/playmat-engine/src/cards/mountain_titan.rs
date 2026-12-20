//! Mountain Titan: "{1}{R}{R}: Until end of turn, whenever you cast a black spell, put a +1/+1 counter on Mountain
//! Titan."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "MountainTitan.MountainTitanDelayedTriggeredAbility",
    "new SpellCastControllerTriggeredAbility(new AddCountersSourceEffect(CounterType.P1P1.createInstance()), StaticFilters.FILTER_SPELL_A, false)",
    is_black_spell,
)];

/// `checkTrigger` only (no intervening-if recheck on resolution): the spell cast is black.
fn is_black_spell(game: &Game, t: &StackItem) -> bool {
    if game
        .resolving_item
        .as_ref()
        .is_some_and(|r| r.card == t.card && r.ability == t.ability && r.from_delayed == t.from_delayed)
    {
        return true;
    }
    let Some(spell) = t.cast_spell else { return false };
    game.colors(spell).contains(&Color::B)
}
