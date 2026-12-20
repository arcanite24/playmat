//! Mindmoil: "Whenever you cast a spell, put the cards in your hand on the bottom of your library in any order,
//! then draw that many cards."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Mindmoil.MindmoilEffect", apply)];

/// Puts every card in your hand on the bottom of your library in any order, then draws that many cards.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let hand = game.player(you).hand.clone();
    let count = hand.len();
    if !put_on_library(game, d, you, &hand, false, true) {
        return None;
    }
    if count > 0 {
        draw(game, you, count);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
