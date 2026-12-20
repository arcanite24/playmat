//! Enter the Infinite: "Draw cards equal to the number of cards in your library, then put a card from your hand on
//! top of your library. You have no maximum hand size until your next turn."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("EnterTheInfinite.PutCardOnLibraryEffect", apply),
    Handler::rule("EnterTheInfinite.MaximumHandSizeEffect", Rule::MaxHandSize(no_max_hand))
        .until_your_next_turn(),
];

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

/// Gives the controller no maximum hand size until their next turn (`MaximumHandSizeControllerEffect` set to
/// `Integer.MAX_VALUE`).
fn no_max_hand(_game: &Game, cx: &StaticCx, seat: Seat) -> Option<usize> {
    (seat == cx.controller).then_some(usize::MAX)
}
