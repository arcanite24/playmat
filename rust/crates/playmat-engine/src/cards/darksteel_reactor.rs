//! Darksteel Reactor: "Indestructible. At the beginning of your upkeep, you may put a charge counter on Darksteel
//! Reactor. When Darksteel Reactor has twenty or more charge counters on it, you win the game."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "DarksteelReactor.DarksteelReactorStateTriggeredAbility",
    "new ControlsPermanentsControllerTriggeredAbility(StaticFilters.FILTER_PERMANENT, ComparisonType.OR_GREATER, 0, new WinGameSourceControllerEffect())",
    twenty_charge_counters,
)];

fn twenty_charge_counters(game: &Game, t: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == t.card && r.ability == t.ability) {
        return true;
    }
    game.obj(t.card).zone == Zone::Battlefield && game.obj(t.card).counter("charge") >= 20
}
