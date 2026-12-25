//! Calculating Lich: "Whenever a creature attacks one of your opponents, that player loses 1 life."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "CalculatingLich.CalculatingLichTriggeredAbility",
    "new AttacksAllTriggeredAbility(new LoseLifeTargetEffect(1), false, StaticFilters.FILTER_PERMANENT_CREATURE, SetTargetPointer.PLAYER, false)",
    attacks_opponent,
)];

/// XMage's `CalculatingLichTriggeredAbility` listens to `DECLARED_ATTACKERS` and checks
/// `game.getCombat().getDefenderId(event.getSourceId())`, where `event.getSourceId()` is always null, so it never
/// triggers in XMage.
fn attacks_opponent(_game: &Game, _item: &StackItem) -> bool {
    false
}
