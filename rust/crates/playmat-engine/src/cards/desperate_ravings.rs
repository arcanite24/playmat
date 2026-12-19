//! Desperate Ravings: "Draw two cards, then discard a card at random."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DesperateRavings.DesperateRavingsEffect", apply)];

/// Draws two cards, then discards one card at random.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    dredge_or_draw(game, d, you, 2);
    if d.stopped() {
        return None;
    }
    discard_at_random(game, you, 1);
    Some(())
}
