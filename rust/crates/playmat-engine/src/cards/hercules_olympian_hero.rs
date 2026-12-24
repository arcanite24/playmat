//! Hercules, Olympian Hero: "Whenever Hercules is dealt damage for the first time each turn, put that many +1/+1
//! counters on him."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "HerculesOlympianHero.HerculesOlympianHeroTriggeredAbility",
    "new DealtDamageToSourceTriggeredAbility(new AddCountersSourceEffect(CounterType.P1P1.createInstance(), SavedDamageValue.MANY), false).setTriggersLimitEachTurn(1)",
    has_damage,
)];

fn has_damage(game: &Game, item: &StackItem) -> bool {
    if game
        .resolving_item
        .as_ref()
        .is_some_and(|r| r.card == item.card && r.ability == item.ability)
    {
        return true;
    }
    item.x > 0
}
