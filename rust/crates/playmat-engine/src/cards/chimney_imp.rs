//! Chimney Imp: "When this creature dies, target opponent puts a card from their hand on top of their library."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ChimneyImp.ChimneyImpEffect", apply)];

/// Target opponent chooses a card in their hand and puts it on top of their library.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(opponent) = cx.player(0) else {
        return Some(());
    };
    let hand = game.player(opponent).hand.clone();
    if hand.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, opponent, &hand, &hand, 1, 1, "Choose a card to put on top of your library")?;
    if let Some(&card) = chosen.first() {
        to_library(game, card, true);
    }
    Some(())
}
