//! Patron of the Nezumi: "Rat offering. Whenever a permanent is put into an opponent's graveyard, that player loses
//! 1 life."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "PatronOfTheNezumi.PatronOfTheNezumiTriggeredAbility",
    "new DiesCreatureTriggeredAbility(Zone.BATTLEFIELD, $0, false, StaticFilters.FILTER_PERMANENT, SetTargetPointer.PLAYER)",
    owner_is_opponent,
)];

fn owner_is_opponent(game: &Game, item: &StackItem) -> bool {
    if game
        .resolving_item
        .as_ref()
        .is_some_and(|r| r.card == item.card && r.ability == item.ability)
    {
        return true;
    }
    if let Some((died, _)) = item.died {
        return game.obj(died).owner != item.controller;
    }
    item.targets
        .iter()
        .flatten()
        .any(|t| matches!(t, Target::Player(p) if *p != item.controller))
}
