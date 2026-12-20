//! Condemn: "Put target attacking creature on the bottom of its owner's library. Its controller gains life equal to
//! its toughness."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Condemn.CondemnEffect", apply)];

/// Uses last known information for the target creature that just left the battlefield to grant its controller life
/// equal to its toughness.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(c) = cx.obj(0) else { return Some(()) };
    let zcc = game.obj(c).zcc;
    let Some(left) = game.watch.left_battlefield.iter().rev().find(|l| l.id == c && l.zcc + 1 == zcc) else {
        return Some(());
    };
    let toughness = game.obj(c).toughness_lki.unwrap_or_else(|| game.obj(c).def.toughness);
    gain_life(game, left.controller, toughness);
    Some(())
}
