//! Rumination: "Draw three cards, then put a card from your hand on top of your library."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Rumination.RuminationEffect", apply)];

/// Draws three cards, then puts one card from the controller's hand on top of their library.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    draw(game, you, 3);
    let hand = game.player(you).hand.clone();
    if hand.is_empty() {
        return Some(());
    }
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, you, &hand, &hand, 1, 1, &rule)?;
    if let Some(card) = chosen.first().copied() {
        to_library(game, card, true);
    }
    Some(())
}
