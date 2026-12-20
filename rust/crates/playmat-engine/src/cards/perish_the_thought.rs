//! Perish the Thought: "Target opponent reveals their hand. You choose a card from it. That player shuffles that card
//! into their library."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PerishTheThought.PerishTheThoughtEffect", apply)];

/// Reveals target opponent's hand, lets the controller choose a card from it, and shuffles that card into its owner's
/// library.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opp) = cx.player(0) else { return Some(()) };
    let hand = game.player(opp).hand.clone();
    if hand.is_empty() {
        return Some(());
    }
    let zcc = game.obj(cx.source_id()).zcc;
    let revealed = hand.iter().map(|&c| (c, Zone::Hand)).collect();
    game.revealed.push(crate::state::Revealed { source: cx.source_id(), zcc, paren: false, cards: revealed });
    let chosen = choose_cards(game, d, you, &hand, &hand, 1, 1, "card in target opponent's hand")?;
    if let Some(&card) = chosen.first() {
        if game.obj(card).zone == Zone::Hand {
            to_library(game, card, true);
            let mut library = std::mem::take(&mut game.player_mut(opp).library);
            game.rng.shuffle(&mut library);
            game.player_mut(opp).library = library;
        }
    }
    Some(())
}
