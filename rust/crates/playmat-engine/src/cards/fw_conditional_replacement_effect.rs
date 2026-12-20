//! ConditionalReplacementEffect: handles the 3-argument kicked form used by Orim's Touch
//! (`ConditionalReplacementEffect(kickedEffect, KickedCondition.ONCE | LockedInCondition(KickedCondition.ONCE), baseEffect)`).
//! Other forms handled natively in `transpile.py` run before this handler.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ConditionalReplacementEffect", apply).args(&[
    "effect",
    "one_of:new LockedInCondition(KickedCondition.ONCE)|KickedCondition.ONCE",
    "effect",
])];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let idx = if cx.item.kicked { 0 } else { 1 };
    if let Some(e) = cx.effects.get(idx) {
        cx.run(game, d, std::slice::from_ref(e));
    }
    Some(())
}
