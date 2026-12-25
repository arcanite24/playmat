//! Fiendlash: "Equipped creature gets +2/+0 and has reach.
//! Whenever equipped creature is dealt damage, it deals damage equal to its power to target player or planeswalker.
//! Equip {2}{R}"

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "Fiendlash.FiendlashTriggeredAbility",
        "new DealtDamageAttachedTriggeredAbility(new FiendlashEffect())",
        any_batch,
    ),
    Handler::effect("Fiendlash.FiendlashEffect", apply),
];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.target(0) else {
        return Some(());
    };
    let (src, src_zcc) = cx.source;
    let src_obj = game.obj(src);
    let creature = cx.item.entering.or_else(|| {
        let attached = if src_obj.zcc == src_zcc { src_obj.attached_to } else { src_obj.lki_attached_to };
        attached.map(|(c, _)| c)
    });
    let Some(creature) = creature else {
        return Some(());
    };
    let damage = if game.obj(creature).zone == Zone::Battlefield {
        game.power_toughness(creature).0
    } else {
        game.obj(creature).power_lki.unwrap_or_else(|| game.power_toughness(creature).0)
    };
    if damage < 1 {
        return Some(());
    }
    if let Target::Obj(t) = target {
        if game.obj(t).zone != Zone::Battlefield {
            return Some(());
        }
    }
    deal_damage(game, creature, target, damage, false);
    Some(())
}
