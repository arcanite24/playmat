//! Stalking Yeti: "When this creature enters, if it's on the battlefield, it deals damage equal to its power to target
//! creature an opponent controls and that creature deals damage equal to its power to this creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("StalkingYeti.StalkingYetiEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    let Some(target) = cx.obj(0) else { return Some(()) };
    if !cx.source_on_battlefield(game) || game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let target_zcc = game.obj(target).zcc;
    let p1 = game.power_toughness(src).0;
    let p2_before = game.power_toughness(target).0;
    deal_damage(game, src, Target::Obj(target), p1, false);
    state_based_actions(game);
    let p2 = if game.obj(target).zone == Zone::Battlefield && game.obj(target).zcc == target_zcc {
        game.power_toughness(target).0
    } else {
        p2_before
    };
    if cx.source_on_battlefield(game) {
        deal_damage(game, target, Target::Obj(src), p2, false);
    }
    Some(())
}
