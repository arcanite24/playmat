//! Curse of Predation: "Enchant player. Whenever a creature attacks enchanted player, put a +1/+1 counter on it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "CurseOfPredation.CurseOfPredationTriggeredAbility",
    "new AttacksAllTriggeredAbility(new AddCountersTargetEffect(CounterType.P1P1.createInstance(), Outcome.BoostCreature), false, StaticFilters.FILTER_PERMANENT_CREATURE, SetTargetPointer.PERMANENT, false)",
    attacks_enchanted_player,
)];

/// `ATTACKER_DECLARED`: the attacking creature (the trigger's target pointer) is attacking the player this Aura
/// enchants (not a planeswalker they control). Checked as it triggers only.
fn attacks_enchanted_player(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    let Some(Target::Obj(attacker)) = item.targets.first().and_then(|g| g.first()).copied() else { return false };
    let Some(enchanted) = game.attached_player(item.card) else { return false };
    let o = game.obj(attacker);
    o.attacking_pw.is_none() && o.attacking == Some(enchanted)
}
