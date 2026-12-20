//! Soul's Grace: "You gain life equal to target creature's power."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SoulsGrace.SoulsGraceEffect", apply)];

/// Controller gains life equal to the target creature's power if positive.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone == Zone::Battlefield {
        let amount = game.power_toughness(target).0;
        if amount > 0 {
            gain_life(game, cx.controller(), amount);
        }
    }
    Some(())
}
