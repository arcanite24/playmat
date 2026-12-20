//! Minions' Murmurs: "You draw X cards and you lose X life, where X is the number of creatures you control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MinionsMurmurs.MinionsMurmursEffect", apply)];

/// Draws cards and loses life equal to the number of creatures the controller controls.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let n = controlled_creatures(game, you).len();
    draw(game, you, n);
    if d.stopped() {
        return None;
    }
    lose_life(game, you, n as i32);
    Some(())
}
