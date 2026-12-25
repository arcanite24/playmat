//! Hezrou: "Whenever one or more creatures you control become blocked, each blocking creature gets -1/-1 until end of
//! turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "Hezrou.HezrouTriggeredAbility",
    "new BecomesBlockedAllTriggeredAbility($0, false, StaticFilters.FILTER_CONTROLLED_CREATURE, false)",
    controlled_creature_blocked,
)];

fn controlled_creature_blocked(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    game.battlefield
        .iter()
        .copied()
        .any(|id| game.obj(id).controller == item.controller && !game.obj(id).blocked_by.is_empty())
}
