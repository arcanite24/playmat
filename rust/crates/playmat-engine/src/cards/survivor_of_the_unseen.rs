//! Survivor of the Unseen: "{T}: Draw two cards, then put a card from your hand on top of your library."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SurvivorOfTheUnseen.SurvivorOfTheUnseenEffect", apply)];

/// Draws two cards, then puts a card from the controller's hand on top of their library.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    draw(game, you, 2);
    let hand = game.player(you).hand.clone();
    if !hand.is_empty() {
        let chosen = choose_cards(game, d, you, &hand, &hand, 1, 1, "card from your hand")?;
        if let Some(&card) = chosen.first() {
            to_library(game, card, true);
        }
    }
    Some(())
}
