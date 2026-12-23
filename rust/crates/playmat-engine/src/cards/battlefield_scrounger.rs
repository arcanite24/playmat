//! Battlefield Scrounger: "Threshold - Put three cards from your graveyard on the bottom of your library: Battlefield
//! Scrounger gets +3/+3 until end of turn. Activate this ability only once each turn, and only if seven or more cards
//! are in your graveyard." (`BattlefieldScroungerCost`)

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::pay_cost(
    "BattlefieldScrounger.BattlefieldScroungerCost",
    can_pay,
    pay,
)];

fn can_pay(game: &Game, cx: &PayCostCx) -> bool {
    game.player(cx.seat).graveyard.len() >= 3
}

fn pay(game: &mut Game, d: &mut dyn Decider, cx: &PayCostCx) -> Option<bool> {
    let gy = game.player(cx.seat).graveyard.clone();
    if gy.len() < 3 {
        return Some(false);
    }
    let chosen = choose_cards(
        game,
        d,
        cx.seat,
        &gy,
        &gy,
        3,
        3,
        "Put three cards from your graveyard on the bottom of your library",
    )?;
    if chosen.len() < 3 {
        return Some(false);
    }
    if !put_on_library(game, d, cx.seat, &chosen, false, true) {
        return None;
    }
    Some(true)
}
