//! Amass the Components: "Draw three cards, then put a card from your hand on the bottom of your library."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("AmassTheComponents.AmassTheComponentsEffect", apply)];

/// Draws three cards, then puts one card from the controller's hand on the bottom of their library.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    draw(game, you, 3);
    let hand = game.player(you).hand.clone();
    if !hand.is_empty() {
        let rule = "card from your hand to put on the bottom of your library";
        let chosen = choose_cards(game, d, you, &hand, &hand, 1, 1, rule)?;
        if let Some(&card) = chosen.first() {
            to_library(game, card, false);
        }
    }
    Some(())
}
