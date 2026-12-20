//! Seifer, Balamb Rival: "First strike. Whenever you attack a player, goad target creature that player controls.
//! Whenever a creature attacking one of your opponents becomes blocked by two or more creatures, that attacking
//! creature gains deathtouch until end of turn."

use super::*;
use crate::card::CardType;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "SeiferBalambRival.SeiferBalambRivalTriggeredAbility",
    "new BecomesBlockedAllTriggeredAbility(new GainAbilityTargetEffect(DeathtouchAbility.getInstance(), Duration.EndOfTurn), false, StaticFilters.FILTER_PERMANENT_CREATURE, true)",
    blocked_by_two_attacking_opponent,
)];

/// `CREATURE_BLOCKED` for a creature attacking an opponent that is blocked by two or more creatures. Returns true on
/// resolution because this is not an intervening "if".
fn blocked_by_two_attacking_opponent(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    let Some(Target::Obj(a)) = item.targets.first().and_then(|g| g.first()).copied() else {
        return false;
    };
    let obj = game.obj(a);
    obj.attacking.is_some_and(|def| def != item.controller)
        && obj
            .blocked_by
            .iter()
            .filter(|b| game.obj(**b).zone == Zone::Battlefield && game.has_type(**b, CardType::Creature))
            .count()
            >= 2
}
