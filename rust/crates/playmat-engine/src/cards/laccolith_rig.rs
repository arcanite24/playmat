//! Laccolith Rig: "Whenever enchanted creature becomes blocked, you may have it deal damage equal to its power to
//! target creature. If you do, the first creature assigns no combat damage this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("LaccolithRig.LaccolithRigEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(own) = game.attached(cx.source_id()) else {
        return Some(());
    };
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(own).zone != Zone::Battlefield || game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let power = game.power_toughness(own).0;
    if power > 0 {
        deal_damage(game, own, Target::Obj(target), power, false);
    }
    Some(())
}
