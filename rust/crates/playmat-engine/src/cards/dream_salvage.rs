//! Dream Salvage: "Draw cards equal to the number of cards target opponent discarded this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DreamSalvage.DreamSalvageEffect", apply)];

/// Draws cards equal to the number of `DISCARDED_CARD` events recorded for the target opponent this turn.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(opp) = cx.player(0) else { return Some(()) };
    let count = game.watch.discarded.iter().filter(|&&s| s == opp).count();
    if count > 0 {
        draw(game, cx.controller(), count);
    }
    Some(())
}
