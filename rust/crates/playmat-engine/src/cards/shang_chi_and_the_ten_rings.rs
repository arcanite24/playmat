//! Shang-Chi and the Ten Rings: "First strike. Whenever you draw a card, put a +1/+1 counter on Shang-Chi. When
//! the tenth +1/+1 counter is put on Shang-Chi, you draw five cards and gain 5 life."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "ShangChiAndTheTenRings.ShangChiAndTheTenRingsTriggeredAbility",
    "new CountersAddedAllTriggeredAbility(new DrawCardSourceControllerEffect(5), CounterType.P1P1, StaticFilters.FILTER_PERMANENT, TargetController.ANY, false)",
    tenth_counter_on_self,
)];

/// Matches when a batch of +1/+1 counters added to this permanent brings its count from below 10 to 10 or more.
/// Guarded on resolution because Java has no intervening-if check.
fn tenth_counter_on_self(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    let Some(Target::Obj(target)) = item.targets.first().and_then(|g| g.first()).copied() else {
        return false;
    };
    if target != item.card {
        return false;
    }
    let after = game.obj(target).counter("+1/+1");
    after - item.x < 10 && 10 <= after
}
