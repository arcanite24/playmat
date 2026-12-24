//! Han Solo, Scrumrat: "Whenever Han Solo, Scrumrat deals damage during your turn, put a +1/+1 counter on another
//! target creature you control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "HanSoloScrumrat.HanSoloScrumratTriggeredAbility",
    "new DealsDamageSourceTriggeredAbility(new AddCountersTargetEffect(CounterType.P1P1.createInstance()))",
    during_your_turn,
)];

fn during_your_turn(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    game.active == Some(item.controller)
}
