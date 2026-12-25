//! Blazing Sunsteel: "Equipped creature gets +1/+0 for each opponent you have.
//! Whenever equipped creature is dealt damage, it deals that much damage to any target.
//! Equip {4}"

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "BlazingSunsteel.BlazingSunsteelTriggeredAbility",
        "new DealtDamageAttachedTriggeredAbility(new BlazingSunsteelEffect())",
        any_batch,
    ),
    Handler::effect("BlazingSunsteel.BlazingSunsteelEffect", apply),
];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let damage = cx.item.x;
    if damage < 1 {
        return Some(());
    }
    let Some(target) = cx.target(0) else {
        return Some(());
    };
    let (src, src_zcc) = cx.source;
    let src_obj = game.obj(src);
    let attached = if src_obj.zcc == src_zcc {
        src_obj.attached_to
    } else {
        src_obj.lki_attached_to
    };
    let Some((creature, _)) = attached else {
        return Some(());
    };
    if let Target::Obj(t) = target {
        if game.obj(t).zone != Zone::Battlefield {
            return Some(());
        }
    }
    deal_damage(game, creature, target, damage, false);
    Some(())
}
