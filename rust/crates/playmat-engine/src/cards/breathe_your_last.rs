//! Breathe Your Last: "Destroy target creature or planeswalker. You gain 1 life for each of its colors."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BreatheYourLast.BreatheYourLastEffect", apply)];

/// Gains 1 life for each color of the targeted permanent (using last known information if it left the battlefield).
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    let colors = game.colors(target).len() as i32;
    if colors > 0 {
        gain_life(game, cx.controller(), colors);
    }
    Some(())
}
