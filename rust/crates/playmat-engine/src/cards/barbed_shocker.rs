//! Barbed Shocker: "Trample. Haste. Whenever Barbed Shocker deals damage to a player, that player discards all the
//! cards in their hand, then draws that many cards."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BarbedShocker.BarbedShockerEffect", apply)];

/// That player discards their entire hand, then draws a card for each card discarded.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(p) = cx.player(0) else { return Some(()) };
    let count = game.player(p).hand.len() as i32;
    if count == 0 {
        return Some(());
    }
    let discarded = discard(game, d, p, count);
    if d.stopped() {
        return None;
    }
    if !discarded.is_empty() {
        draw(game, p, discarded.len());
    }
    Some(())
}
