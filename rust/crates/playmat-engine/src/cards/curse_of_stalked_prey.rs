//! Curse of Stalked Prey: "Enchant player. Whenever a creature deals combat damage to enchanted player, put a +1/+1
//! counter on that creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "CurseOfStalkedPrey.CurseOfStalkedPreyTriggeredAbility",
    "new DealsDamageToAPlayerAllTriggeredAbility(new AddCountersTargetEffect(CounterType.P1P1.createInstance()), StaticFilters.FILTER_PERMANENT_CREATURE, false, SetTargetPointer.PERMANENT, true, false, TargetController.ANY)",
    damaged_enchanted,
)];

/// Checks that the damaging creature attacked the enchanted player directly (no intervening-if recheck on resolve).
fn damaged_enchanted(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    let s = game.obj(item.card);
    if s.zone != Zone::Battlefield || item.ability.is_some_and(|(_, z)| s.zcc != z) {
        return false;
    }
    let Some(enchanted) = s.attached_to_player else { return false };
    let Some(Target::Obj(attacker)) = item.targets.first().and_then(|g| g.first()).copied() else {
        return false;
    };
    let o = game.obj(attacker);
    o.attacking == Some(enchanted) && o.attacking_pw.is_none()
}
