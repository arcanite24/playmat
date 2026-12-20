//! Raking Canopy: "Whenever a creature with flying attacks you, Raking Canopy deals 4 damage to it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "RakingCanopy.RakingCanopyTriggeredAbility",
    "new AttackedByCreatureTriggeredAbility(new DamageTargetEffect(4), false, SetTargetPointer.PERMANENT, StaticFilters.FILTER_CREATURE_FLYING)",
    attacks_you_directly,
)];

/// `ATTACKER_DECLARED` with a flying creature attacking you directly (not a planeswalker); returns true on resolution
/// since Java has no intervening-if check.
fn attacks_you_directly(game: &Game, t: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == t.card && r.ability == t.ability) {
        return true;
    }
    let Some(Target::Obj(attacker)) = t.targets.first().and_then(|g| g.first()).copied() else {
        return false;
    };
    let o = game.obj(attacker);
    o.attacking == Some(t.controller) && o.attacking_pw.is_none()
}
