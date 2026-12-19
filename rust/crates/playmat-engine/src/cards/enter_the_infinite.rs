//! Enter the Infinite: "...then put a card from your hand on top of your library."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("EnterTheInfinite.PutCardOnLibraryEffect", apply)];

/// Chooses a card from the controller's hand and puts it on top of their library (`TargetCardInHand`,
/// `putCardsOnTopOfLibrary`).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let hand = game.player(you).hand.clone();
    if hand.is_empty() {
        return Some(());
    }
    let Some(&card) = choose_cards(game, d, you, &hand, &hand, 1, 1, "put on top of your library")?.first() else {
        return Some(());
    };
    if game.obj(card).zone == Zone::Hand {
        to_library(game, card, true);
    }
    Some(())
}
