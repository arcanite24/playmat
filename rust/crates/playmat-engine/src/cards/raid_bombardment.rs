//! Raid Bombardment: "Whenever a creature you control with power 2 or less attacks, Raid Bombardment deals 1 damage
//! to the player or planeswalker that creature is attacking."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "RaidBombardment.RaidBombardmentTriggeredAbility",
        "new AttacksAllTriggeredAbility(new RaidBombardmentDamageEffect(), false, StaticFilters.FILTER_CONTROLLED_CREATURE, SetTargetPointer.PERMANENT, false)",
        power_two_or_less,
    ),
    Handler::effect("RaidBombardment.RaidBombardmentDamageEffect", apply),
];

/// `ATTACKER_DECLARED` where the attacking creature you control has power 2 or less. Checked only as it triggers so
/// buffing or removing the attacker before resolution does not cancel the damage.
fn power_two_or_less(game: &Game, t: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == t.card && r.ability == t.ability) {
        return true;
    }
    if game.active != Some(t.controller) {
        return false;
    }
    let Some(Target::Obj(attacker)) = t.targets.first().and_then(|g| g.first()).copied() else {
        return false;
    };
    game.power_toughness(attacker).0 <= 2
}

/// Deals 1 damage to the player or planeswalker that creature is attacking (`game.getCombat().getDefenderId`).
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let target = cx
        .item
        .targets
        .first()
        .and_then(|g| g.first())
        .and_then(|t| match *t {
            Target::Obj(attacker) => {
                let o = game.obj(attacker);
                if let Some((pw, zcc)) = o.attacking_pw {
                    if game.obj(pw).zone == Zone::Battlefield && game.obj(pw).zcc == zcc {
                        return Some(Target::Obj(pw));
                    }
                }
                o.attacking.map(Target::Player)
            }
            Target::Player(p) => Some(Target::Player(p)),
        })
        .unwrap_or_else(|| Target::Player(game.opponent(cx.controller())));
    deal_damage(game, cx.source_id(), target, 1, false);
    Some(())
}
