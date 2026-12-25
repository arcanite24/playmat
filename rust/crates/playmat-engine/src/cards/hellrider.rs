//! Hellrider: "Whenever a creature you control attacks, Hellrider deals 1 damage to the player or planeswalker it's
//! attacking."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "Hellrider.HellriderTriggeredAbility",
        "new AttacksCreatureYouControlTriggeredAbility(new HellriderDamageEffect(), false, StaticFilters.FILTER_CONTROLLED_CREATURE, true)",
        any_batch,
    ),
    Handler::effect("Hellrider.HellriderDamageEffect", apply),
];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(attacker) = cx.obj(0) else {
        return Some(());
    };
    let o = game.obj(attacker);
    let target = if let Some((pw, zcc)) = o.attacking_pw {
        let pwo = game.obj(pw);
        if pwo.zone == Zone::Battlefield && pwo.zcc == zcc {
            Target::Obj(pw)
        } else {
            return Some(());
        }
    } else if let Some(p) = o.attacking {
        Target::Player(p)
    } else {
        Target::Player(game.opponent(cx.controller()))
    };
    deal_damage(game, cx.source_id(), target, 1, false);
    Some(())
}
