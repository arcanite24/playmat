//! Sporogenesis: "At the beginning of your upkeep, you may put a fungus counter on target nontoken creature.
//! Whenever a creature with a fungus counter on it dies, create a 1/1 green Saproling creature token for each fungus
//! counter on that creature. When Sporogenesis leaves the battlefield, remove all fungus counters from all creatures."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "Sporogenesis.SporogenesisTriggeredAbility",
        "new DiesCreatureTriggeredAbility(new CreateTokenEffect(new SaprolingToken(), new SporogenesisCount()), false, StaticFilters.FILTER_PERMANENT_A_CREATURE, true)",
        had_fungus_counter,
    ),
    Handler::value("Sporogenesis.SporogenesisCount", fungus_count),
];

fn had_fungus_counter(game: &Game, t: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == t.card && r.ability == t.ability) {
        return true;
    }
    let Some((died, _)) = t.died else { return false };
    game.obj(died)
        .lki_counters
        .iter()
        .filter(|(k, _)| k == "fungus")
        .map(|(_, n)| *n)
        .sum::<i32>()
        > 0
}

fn fungus_count(game: &Game, _you: Seat, _source: ObjId, _x: i32) -> i32 {
    let Some(item) = game.resolving_item.as_ref() else {
        return 0;
    };
    let Some(died) = item
        .died
        .map(|(id, _)| id)
        .or_else(|| item.targets.first().and_then(|g| g.first()).and_then(|t| if let Target::Obj(o) = *t { Some(o) } else { None }))
    else {
        return 0;
    };
    game.obj(died)
        .lki_counters
        .iter()
        .filter(|(k, _)| k == "fungus")
        .map(|(_, n)| *n)
        .sum()
}
