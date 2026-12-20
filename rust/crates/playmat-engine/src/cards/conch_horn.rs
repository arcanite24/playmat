//! Conch Horn: "{1}, {T}, Sacrifice Conch Horn: Draw two cards, then put a card from your hand on top of your
//! library."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ConchHorn.ConchHornEffect", apply)];

/// Draws two cards, then lets the controller put a card from their hand on top of their library.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    draw(game, controller, 2);
    let hand = game.player(controller).hand.clone();
    if !hand.is_empty() {
        game.set_card_prompt("Put a card from your hand on top of your library", &hand);
        let chosen = choose_cards(game, d, controller, &hand, &hand, 1, 1, "");
        game.card_prompt = None;
        let chosen = chosen?;
        if let Some(&c) = chosen.first() {
            if game.obj(c).zone == Zone::Hand {
                to_library(game, c, true);
            }
        }
    }
    Some(())
}
