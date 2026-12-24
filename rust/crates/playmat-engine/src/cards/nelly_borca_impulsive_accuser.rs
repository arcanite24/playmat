//! Nelly Borca, Impulsive Accuser: "Vigilance. Whenever Nelly Borca attacks, suspect target creature. Then goad
//! all suspected creatures. Whenever one or more creatures an opponent controls deal combat damage to one or more
//! of your opponents, you and the controller of those creatures each draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "NellyBorcaImpulsiveAccuser.NellyBorcaTriggeredAbility",
    "new DealsDamageToAPlayerAllTriggeredAbility(new DrawCardSourceControllerEffect(1), StaticFilters.FILTER_OPPONENTS_PERMANENT_CREATURE, false, SetTargetPointer.PLAYER, true, false, TargetController.OPPONENT)",
    opponent_damages_other_opponent,
)];

fn opponent_damages_other_opponent(_game: &Game, item: &StackItem) -> bool {
    item.targets
        .first()
        .and_then(|g| g.first())
        .is_some_and(|t| matches!(t, Target::Player(p) if *p != item.controller))
}
