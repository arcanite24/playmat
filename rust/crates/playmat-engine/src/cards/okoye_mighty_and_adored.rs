//! Okoye, Mighty and Adored: "When Okoye enters, you become the monarch. At the beginning of combat on your turn,
//! put a +1/+1 counter on target creature. Whenever that creature attacks the monarch this turn, it gains double
//! strike and trample until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "OkoyeMightyAndAdored.OkoyeMightyAndAdoredDelayedTriggeredAbility",
    "new AttacksAllTriggeredAbility(new GainAbilityTargetEffect(DoubleStrikeAbility.getInstance(), Duration.EndOfTurn), false, StaticFilters.FILTER_PERMANENT_CREATURE, SetTargetPointer.PERMANENT, false)",
    that_creature_attacks_monarch,
)];

/// Matches `OkoyeMightyAndAdoredDelayedTriggeredAbility.checkTrigger`: the tracked target creature attacks the
/// current monarch player directly.
fn that_creature_attacks_monarch(game: &Game, item: &StackItem) -> bool {
    let Some(holder) = item.from_delayed else { return false };
    if game.resolving_item.as_ref().is_some_and(|r| r.from_delayed == Some(holder)) {
        return true;
    }
    let Some(dt) = game.delayed_triggers.iter().find(|d| d.holder == holder) else { return false };
    let Some(Target::Obj(target)) = dt.targets.first().and_then(|ts| ts.first()).copied() else { return false };
    let Some(target_zcc) = dt.target_zcc.first().and_then(|zs| zs.first()).copied() else { return false };
    let Some(Target::Obj(attacker)) = item.targets.first().and_then(|ts| ts.first()).copied() else { return false };
    let Some(monarch) = game.monarch else { return false };
    attacker == target
        && game.obj(target).zone == Zone::Battlefield
        && game.obj(target).zcc == target_zcc
        && game.obj(attacker).attacking_pw.is_none()
        && game.obj(attacker).attacking == Some(monarch)
}
