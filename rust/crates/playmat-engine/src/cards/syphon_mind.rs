//! Syphon Mind: "Each other player discards a card. You draw a card for each card discarded this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SyphonMind.SyphonMindEffect", apply)];

/// Each other living player discards a card in turn order, then the controller draws that many cards.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut amount = 0usize;
    for i in 1..game.seats() {
        let p = (you + i) % game.seats();
        if game.player(p).lost {
            continue;
        }
        let discarded = discard(game, d, p, 1);
        if d.stopped() {
            return None;
        }
        amount += discarded.len();
    }
    if amount > 0 {
        draw(game, you, amount);
    }
    Some(())
}
