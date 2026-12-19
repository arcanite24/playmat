//! Orim's Thunder: "Kicker {R}. Destroy target artifact or enchantment. If this spell was kicked, it deals damage
//! equal to that permanent's mana value to target creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("OrimsThunder.OrimsThunderDamageEffect", apply)];

/// If kicked, deals damage equal to the first target permanent's (LKI) mana value to the second target creature.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.item.kicked {
        return Some(());
    }
    let Some(second) = cx.obj(1) else {
        return Some(());
    };
    if game.obj(second).zone != Zone::Battlefield {
        return Some(());
    }
    let damage = cx
        .obj(0)
        .map_or(0, |first| {
            let o = game.obj(first);
            o.lki_def.as_ref().unwrap_or(&o.def).mana_value() as i32
        });
    deal_damage(game, cx.source_id(), Target::Obj(second), damage, false);
    Some(())
}
