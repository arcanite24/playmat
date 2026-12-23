//! Valgavoth, Harrower of Souls: "Whenever an opponent loses life for the first time during each of their turns,
//! put a +1/+1 counter on Valgavoth, Harrower of Souls and draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "ValgavothHarrowerOfSouls.ValgavothHarrowerOfSoulsTriggeredAbility",
    "new LoseLifeFirstTimeEachTurnTriggeredAbility(new AddCountersSourceEffect(CounterType.P1P1.createInstance()), TargetController.OPPONENT, false, true)",
    check,
)];

fn check(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    if let Some(Target::Player(p)) = item.targets.first().and_then(|g| g.first()) {
        return game.active == Some(*p);
    }
    game.active.is_some_and(|a| a != item.controller)
}
