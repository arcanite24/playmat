//! Expansion Algorithm: "Proliferate X times."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ExpansionAlgorithm.ExpansionAlgorithmEffect", apply)];

/// Proliferates X times for the controller.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let x = cx.item.x.max(0);
    for _ in 0..x {
        if !proliferate(game, d, you) {
            return None;
        }
    }
    Some(())
}
