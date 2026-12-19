//! Forget: "Target player discards two cards, then draws as many cards as they discarded this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Forget.ForgetEffect", apply)];

/// Target player discards up to two cards, then draws a card for each card discarded this way.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(p) = cx.player(0) else { return Some(()) };
    let discarded = discard(game, d, p, 2);
    if d.stopped() {
        return None;
    }
    if !discarded.is_empty() {
        dredge_or_draw(game, d, p, discarded.len());
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
