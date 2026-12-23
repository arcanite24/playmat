//! Spinning Darkness: "You may exile the top three black cards of your graveyard rather than pay Spinning
//! Darkness's mana cost."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::pay_cost("SpinningDarkness.SpinningDarknessCost", can_pay, pay)];

fn black_cards_in_graveyard(game: &Game, seat: Seat) -> Vec<ObjId> {
    game.player(seat)
        .graveyard
        .iter()
        .copied()
        .filter(|&id| game.colors(id).contains(&Color::B))
        .collect()
}

fn can_pay(game: &Game, cx: &PayCostCx) -> bool {
    black_cards_in_graveyard(game, cx.seat).len() >= 3
}

fn pay(game: &mut Game, _d: &mut dyn Decider, cx: &PayCostCx) -> Option<bool> {
    let black = black_cards_in_graveyard(game, cx.seat);
    if black.len() < 3 {
        return Some(false);
    }
    // Top three cards in XMage's graveyard order are the last three entries.
    let to_exile: Vec<ObjId> = black[black.len() - 3..].to_vec();
    for id in to_exile {
        game.move_to(id, Zone::Exile);
    }
    Some(true)
}
