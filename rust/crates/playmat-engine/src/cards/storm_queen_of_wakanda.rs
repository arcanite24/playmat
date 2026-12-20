//! Storm, Queen of Wakanda: "Flying. Whenever Storm attacks, until end of turn, another target attacking creature
//! gains flying and gets +X/+0, where X is Storm's power. Whenever a creature with flying attacks you, Storm deals
//! damage equal to her power to that creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "StormQueenOfWakanda.StormQueenOfWakandaTriggeredAbility",
    "new AttacksAllTriggeredAbility(new DamageTargetEffect(SourcePermanentPowerValue.NOT_NEGATIVE), false, StaticFilters.FILTER_PERMANENT_CREATURE, SetTargetPointer.PERMANENT, false)",
    flyer_attacks_you,
)];

/// `ATTACKER_DECLARED` where a creature with flying is attacking you directly (not a planeswalker you control).
/// Checked only as it triggers so losing flying before resolution does not cancel the damage.
fn flyer_attacks_you(game: &Game, t: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == t.card && r.ability == t.ability) {
        return true;
    }
    let Some(Target::Obj(attacker)) = t.targets.first().and_then(|g| g.first()).copied() else {
        return false;
    };
    let o = game.obj(attacker);
    o.attacking == Some(t.controller)
        && o.attacking_pw.is_none()
        && game.has_ability(attacker, &AbilityDef::FlyingAbility)
}
