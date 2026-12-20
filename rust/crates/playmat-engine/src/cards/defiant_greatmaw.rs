//! Defiant Greatmaw: "When Defiant Greatmaw enters the battlefield, put two -1/-1 counters on target creature you
//! control. Whenever you put one or more -1/-1 counters on Defiant Greatmaw, remove a -1/-1 counter from another
//! target creature you control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "DefiantGreatmaw.DefiantGreatmawTriggeredAbility",
    "new CountersAddedAllTriggeredAbility(new RemoveCounterTargetEffect(CounterType.M1M1.createInstance()), CounterType.M1M1, StaticFilters.FILTER_PERMANENT, TargetController.YOU, false)",
    on_self,
)];

/// `checkTrigger`: you put one or more -1/-1 counters on Defiant Greatmaw itself (the base trigger's pointer before
/// target selection overwrites `t.targets`). Returns true on resolution once the chosen target is set.
fn on_self(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    matches!(item.targets.first().and_then(|g| g.first()), Some(Target::Obj(o)) if *o == item.card)
}
