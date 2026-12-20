//! Ghastly Discovery: "Draw two cards, then discard a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("GhastlyDiscovery.GhastlyDiscoveryEffect", apply)];

/// Draws two cards, then discards a card.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    draw(game, you, 2);
    discard(game, d, you, 1);
    if d.stopped() {
        return None;
    }
    Some(())
}
