//! Backlash: "Tap target untapped creature. That creature deals damage equal to its power to its controller."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Backlash.BacklashEffect", apply)];

/// Tap the targeted creature, then that creature deals damage equal to its power to its controller.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(target).zone != Zone::Battlefield || game.obj(target).phased_out {
        return Some(());
    }
    tap(game, target);
    let ctrl = game.obj(target).controller;
    let power = game.power_toughness(target).0;
    if power > 0 {
        deal_damage(game, target, Target::Player(ctrl), power, false);
    }
    Some(())
}
