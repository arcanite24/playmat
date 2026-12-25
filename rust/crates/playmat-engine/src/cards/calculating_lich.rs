//! Calculating Lich: "Whenever a creature attacks one of your opponents, that player loses 1 life."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "CalculatingLich.CalculatingLichTriggeredAbility",
    "new AttacksAllTriggeredAbility(new LoseLifeTargetEffect(1), false, StaticFilters.FILTER_PERMANENT_CREATURE, SetTargetPointer.PLAYER, false)",
    attacks_opponent,
)];

fn attacks_opponent(_game: &Game, item: &StackItem) -> bool {
    item.targets
        .first()
        .and_then(|ts| ts.first())
        .is_some_and(|t| matches!(*t, Target::Player(p) if p != item.controller))
}
