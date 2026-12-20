//! `FlipCoinEffect`: flips a coin and runs optional won/lost effects (handles the 0-arg and 3-arg constructors
//! that `transpile.py` does not emit directly).

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("FlipCoinEffect", apply).args(&["effect", "effect", "text"])];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let won = cx.effects.first().cloned().into_iter().collect();
    let lost = cx.effects.get(1).cloned().into_iter().collect();
    cx.run(game, d, &[EffectDef::FlipCoinEffect { won, lost }]);
    if d.stopped() {
        return None;
    }
    Some(())
}
