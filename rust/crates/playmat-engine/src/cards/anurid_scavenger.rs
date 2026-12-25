//! Anurid Scavenger: "At the beginning of your upkeep, sacrifice Anurid Scavenger unless you put a card from
//! your graveyard on the bottom of your library."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::pay_cost("AnuridScavenger.AnuridScavengerCost", can_pay, pay)];

fn can_pay(game: &Game, cx: &PayCostCx) -> bool {
    !game.player(cx.seat).graveyard.is_empty()
}

fn pay(game: &mut Game, d: &mut dyn Decider, cx: &PayCostCx) -> Option<bool> {
    let gy = game.player(cx.seat).graveyard.clone();
    if gy.is_empty() {
        return Some(false);
    }
    let chosen = choose_cards(
        game,
        d,
        cx.seat,
        &gy,
        &gy,
        1,
        1,
        "sacrifice unless you put a card from your graveyard on the bottom of your library",
    )?;
    let Some(&card) = chosen.first() else {
        return Some(false);
    };
    if game.obj(card).zone != Zone::Graveyard {
        return Some(false);
    }
    to_library(game, card, false);
    Some(true)
}
