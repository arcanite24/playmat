//! Colonel Autumn: "Lifelink. Exploit. Other legendary creatures you control have exploit. Whenever a creature you
//! control exploits a creature, put a +1/+1 counter on each creature you control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "ColonelAutumn.ColonelAutumnTriggeredAbility",
    "new ExploitedCreatureAnyTriggeredAbility(new AddCountersAllEffect(CounterType.P1P1.createInstance(), StaticFilters.FILTER_PERMANENT_CREATURE_CONTROLLED))",
    yours_exploits_creature,
)];

/// `EXPLOITED_CREATURE`: the exploiter (as it last was) is a creature you control and the exploited permanent (as
/// it last was) is a creature. Checked as it triggers only.
fn yours_exploits_creature(game: &Game, item: &StackItem) -> bool {
    let same = |r: &StackItem| r.card == item.card && r.ability == item.ability;
    if game.checking_item.as_ref().is_some_and(same) || game.resolving_item.as_ref().is_some_and(same) {
        return true;
    }
    let (Some(exploiter), Some(exploited)) = (item.entering, item.sacrificed_permanent) else {
        return false;
    };
    game.has_type(exploiter, CardType::Creature)
        && game.obj(exploiter).controller == item.controller
        && game.has_type(exploited, CardType::Creature)
}
