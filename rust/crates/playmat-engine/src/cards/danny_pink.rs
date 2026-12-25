//! Danny Pink: "Mentor. Creatures you control have 'Whenever one or more counters are put on this creature for the
//! first time each turn, draw a card.'"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "DannyPink.DannyPinkTriggeredAbility",
    "new CountersAddedAllTriggeredAbility(new DrawCardSourceControllerEffect(1), null, StaticFilters.FILTER_PERMANENT_CREATURE, TargetController.ANY, true)",
    self_only,
)];

fn self_only(game: &Game, item: &StackItem) -> bool {
    let same = |r: &StackItem| r.card == item.card && r.ability == item.ability;
    if game.checking_item.as_ref().is_some_and(same) || game.resolving_item.as_ref().is_some_and(same) {
        return true;
    }
    item.targets.first().and_then(|g| g.first()).copied() == Some(Target::Obj(item.card))
}
