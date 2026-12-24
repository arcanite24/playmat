//! Lonis, Genetics Expert: "Evolve. Whenever one or more +1/+1 counters are put on Lonis, investigate that many
//! times."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "LonisGeneticsExpert.LonisGeneticsExpertTriggeredAbility",
    "new CountersAddedAllTriggeredAbility(new InvestigateEffect(SavedDamageValue.MANY), CounterType.P1P1, StaticFilters.FILTER_PERMANENT, TargetController.ANY, false)",
    on_this,
)];

fn on_this(_game: &Game, t: &StackItem) -> bool {
    t.x > 0 && t.targets.first().is_some_and(|ts| ts.contains(&Target::Obj(t.card)))
}
