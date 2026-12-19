//! Krav, the Unredeemed: "{B}, Sacrifice X creatures: Target player draws X cards and gains X life. Put X +1/+1
//! counters on Krav, the Unredeemed."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("KravTheUnredeemed.KravTheUnredeemedEffect", apply)];

/// Target player draws X cards and gains X life, and X +1/+1 counters are put on Krav, the Unredeemed.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let x = cx.item.x;
    if let Some(target) = cx.player(0) {
        if x > 0 {
            draw(game, target, x as usize);
        }
        gain_life(game, target, x);
    }
    if x > 0 && cx.source_on_battlefield(game) {
        add_counters_by(game, cx.source_id(), "+1/+1", x, Some(cx.controller()));
    }
    Some(())
}
