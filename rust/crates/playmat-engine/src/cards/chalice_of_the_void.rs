//! Chalice of the Void: "Chalice of the Void enters with X charge counters on it. Whenever a player casts a spell
//! with mana value equal to the number of charge counters on Chalice of the Void, counter that spell."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "ChaliceOfTheVoid.ChaliceOfTheVoidTriggeredAbility",
    "new SpellCastAllTriggeredAbility(new CounterTargetEffect(), StaticFilters.FILTER_SPELL_A, false, SetTargetPointer.SPELL)",
    matches_charge_counters,
)];

/// `SPELL_CAST` whose mana value (including X, carried in `t.x`) equals the number of charge counters on this
/// permanent. No intervening-if clause, so returns `true` on resolution.
fn matches_charge_counters(game: &Game, t: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == t.card && r.ability == t.ability) {
        return true;
    }
    let chalice = game.obj(t.card);
    chalice.zone == Zone::Battlefield && t.x == chalice.counter("charge")
}
