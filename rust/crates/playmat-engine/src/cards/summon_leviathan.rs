//! Summon: Leviathan: "II, III - Until end of turn, whenever a Kraken, Leviathan, Merfolk, Octopus, or Serpent
//! attacks, draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "SummonLeviathan.SummonLeviathanTriggeredAbility",
    "new AttacksAllTriggeredAbility(new DrawCardSourceControllerEffect(1), false, StaticFilters.FILTER_PERMANENT_CREATURE, SetTargetPointer.PERMANENT, false)",
    is_sea_creature,
)];

fn is_sea_creature(game: &Game, item: &StackItem) -> bool {
    let Some(id) = item.targets.first().and_then(|g| g.first()).and_then(|t| match t {
        Target::Obj(id) => Some(*id),
        Target::Player(_) => None,
    }) else {
        return false;
    };
    ["Kraken", "Leviathan", "Merfolk", "Octopus", "Serpent"]
        .iter()
        .any(|s| game.has_subtype(id, s))
}
