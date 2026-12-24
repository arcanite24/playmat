//! Skophos Maze-Warden: "{1}: Skophos Maze-Warden gets +1/-1 until end of turn. Whenever another creature becomes the
//! target of an ability of a land you control named Labyrinth of Skophos, you may have Skophos Maze-Warden fight
//! that creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "SkophosMazeWarden.SkophosMazeWardenTriggeredAbility",
    "new BecomesTargetAnyTriggeredAbility(new FightTargetSourceEffect(), StaticFilters.FILTER_ANOTHER_CREATURE, StaticFilters.FILTER_SPELL_OR_ABILITY_A, SetTargetPointer.PERMANENT, true)",
    by_labyrinth_of_skophos,
)];

/// Checks that the targeting stack object is an activated or triggered ability of a land you control named
/// "Labyrinth of Skophos".
fn by_labyrinth_of_skophos(game: &Game, t: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == t.card && r.ability == t.ability) {
        return true;
    }
    let Some(last) = game.stack.last() else {
        return false;
    };
    if last.ability.is_none() && last.delayed.is_none() {
        return false;
    }
    let src = last.card;
    let obj = game.obj(src);
    obj.controller == t.controller
        && (obj.zone == Zone::Battlefield && game.has_type(src, CardType::Land) || obj.def.is(CardType::Land))
        && obj.name() == "Labyrinth of Skophos"
}
