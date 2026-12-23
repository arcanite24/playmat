//! Gurzigost: "At the beginning of your upkeep, sacrifice Gurzigost unless you put two cards from your graveyard on
//! the bottom of your library. {G}{G}, Discard a card: You may have Gurzigost assign its combat damage this turn as
//! though it weren't blocked."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::pay_cost("Gurzigost.GurzigostCost", can_pay, pay)];

fn can_pay(game: &Game, cx: &PayCostCx) -> bool {
    game.player(cx.seat).graveyard.len() >= 2
}

fn pay(game: &mut Game, d: &mut dyn Decider, cx: &PayCostCx) -> Option<bool> {
    let gy = game.player(cx.seat).graveyard.clone();
    if gy.len() < 2 {
        return Some(false);
    }
    let chosen = choose_cards(
        game,
        d,
        cx.seat,
        &gy,
        &gy,
        2,
        2,
        "two cards from your graveyard to put on the bottom of your library",
    )?;
    if chosen.len() < 2 {
        return Some(false);
    }
    if !put_on_library(game, d, cx.seat, &chosen, false, true) {
        return None;
    }
    Some(true)
}
