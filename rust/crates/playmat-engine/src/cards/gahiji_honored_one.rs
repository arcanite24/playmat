//! Gahiji, Honored One: "Whenever a creature attacks one of your opponents or a planeswalker an opponent controls,
//! that creature gets +2/+0 until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "GahijiHonoredOne.GahijiHonoredOneTriggeredAbility",
    "new AttacksAllTriggeredAbility(new BoostTargetEffect(2, 0, Duration.EndOfTurn), false, StaticFilters.FILTER_PERMANENT_CREATURE, SetTargetPointer.PERMANENT, false)",
    attacks_opponent_or_pw,
)];

/// `ATTACKER_DECLARED` where the attacking creature's defending player (player attacked, or controller of planeswalker
/// attacked) is an opponent. No intervening-if clause, so returns `true` on resolution.
fn attacks_opponent_or_pw(game: &Game, t: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == t.card && r.ability == t.ability) {
        return true;
    }
    let Some(Target::Obj(attacker)) = t.targets.first().and_then(|ts| ts.first()).copied() else {
        return false;
    };
    game.obj(attacker).attacking.is_some_and(|defender| defender != t.controller)
}
