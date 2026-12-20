//! Baleful Stare: "Target opponent reveals their hand. You draw a card for each Mountain and red card in it."

use super::*;
use crate::card::Color;

pub const HANDLERS: &[Handler] = &[Handler::effect("BalefulStare.BalefulStareEffect", apply)];

/// Counts Mountain and red cards in target opponent's hand (`RevealHandTargetEffect` ran before this), then draws
/// that many cards.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.player(0) else { return Some(()) };
    let count = game
        .player(target)
        .hand
        .iter()
        .filter(|&&c| game.has_subtype(c, "Mountain") || game.colors(c).contains(&Color::R))
        .count();
    if count > 0 {
        draw(game, cx.controller(), count);
    }
    Some(())
}
