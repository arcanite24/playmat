//! Stunted Growth: "Target player chooses three cards from their hand and puts them on top of their library in any
//! order."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("StuntedGrowth.StuntedGrowthEffect", apply)];

/// Target player chooses up to three (exactly min(3, hand size)) cards from their hand and puts them on top of their
/// library in any order.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target_player) = cx.player(0) else { return Some(()) };
    let hand = game.player(target_player).hand.clone();
    let n = 3usize.min(hand.len());
    if n == 0 {
        return Some(());
    }
    let chosen = choose_cards(game, d, target_player, &hand, &hand, n, n, "")?;
    if !put_on_library(game, d, target_player, &chosen, true, true) {
        return None;
    }
    Some(())
}
