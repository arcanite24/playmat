//! Soulblade Corrupter: "Whenever a creature with a +1/+1 counter on it attacks one of your opponents, that creature
//! gains deathtouch until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "SoulbladeCorrupter.SoulbladeCorrupterTriggeredAbility",
    r#"new AttacksAllTriggeredAbility(new GainAbilityTargetEffect(DeathtouchAbility.getInstance(), Duration.EndOfTurn).setText("that creature gains deathtouch until end of turn"), false, StaticFilters.FILTER_CREATURE_P1P1, SetTargetPointer.PERMANENT, false)"#,
    attacks_opponent,
)];

/// Only triggers when the attacking creature is attacking one of the ability controller's opponents.
/// No intervening-if recheck on resolution.
fn attacks_opponent(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    let Some(Target::Obj(attacker)) = item.targets.first().and_then(|ts| ts.first()).copied() else {
        return false;
    };
    game.obj(attacker).attacking.is_some_and(|defender| defender != item.controller)
}
