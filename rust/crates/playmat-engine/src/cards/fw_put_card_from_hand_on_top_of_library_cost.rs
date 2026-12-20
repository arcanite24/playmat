//! `PutCardFromHandOnTopOfLibraryCost`: put a card from your hand on top of your library.

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::pay_cost("PutCardFromHandOnTopOfLibraryCost", can_pay, pay)];

fn can_pay(game: &Game, cx: &PayCostCx) -> bool {
    !game.player(cx.seat).hand.is_empty()
}

fn pay(game: &mut Game, d: &mut dyn Decider, cx: &PayCostCx) -> Option<bool> {
    let hand = game.player(cx.seat).hand.clone();
    if hand.is_empty() {
        return Some(false);
    }
    let chosen = choose_cards_with(game, d, cx.seat, &hand, &hand, 1, 1, "", true)?;
    let Some(&card) = chosen.first() else {
        return Some(false);
    };
    to_library(game, card, true);
    Some(game.obj(card).zone == Zone::Library)
}
