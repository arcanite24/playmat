//! Withering Gaze: "Target opponent reveals their hand. You draw a card for each Forest and green card in it."

use super::*;
use crate::card::Color;

pub const HANDLERS: &[Handler] = &[Handler::effect("WitheringGaze.WitheringGazeEffect", apply)];

/// Draws a card for each Forest or green card in the targeted opponent's hand.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target_player) = cx.player(0) else {
        return Some(());
    };
    let count = game
        .player(target_player)
        .hand
        .iter()
        .filter(|&&c| game.has_subtype(c, "Forest") || game.colors(c).contains(&Color::G))
        .count();
    if count > 0 {
        draw(game, cx.controller(), count);
    }
    Some(())
}
