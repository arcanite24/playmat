//! Teferi's Puzzle Box: "At the beginning of each player's draw step, that player puts the cards in their hand on
//! the bottom of their library in any order, then draws that many cards."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TeferisPuzzleBox.TeferisPuzzleBoxEffect", apply)];

/// Active player puts their hand on the bottom of their library in any order, then draws that many cards.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0).or(game.active) else { return Some(()) };
    let hand = game.player(player).hand.clone();
    let count = hand.len();
    if !put_on_library(game, d, player, &hand, false, true) {
        return None;
    }
    if count > 0 {
        draw(game, player, count);
    }
    Some(())
}
