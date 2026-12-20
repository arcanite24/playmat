//! `ExileTopCreatureCardOfGraveyardCost`: "exile the top creature card of your graveyard".
//! The engine stores each graveyard bottom-first, so the top card is at the end (`.rev()`).

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::pay_cost("ExileTopCreatureCardOfGraveyardCost", can_pay, pay)];

fn required_amount(args: &[String]) -> usize {
    args.first().and_then(|s| s.trim().parse::<usize>().ok()).unwrap_or(1)
}

fn can_pay(game: &Game, cx: &PayCostCx) -> bool {
    let amount = required_amount(cx.args);
    if amount == 0 {
        return true;
    }
    let gy = &game.player(cx.seat).graveyard;
    gy.len() >= amount && gy.iter().any(|&c| game.has_type(c, CardType::Creature))
}

fn pay(game: &mut Game, _d: &mut dyn Decider, cx: &PayCostCx) -> Option<bool> {
    let amount = required_amount(cx.args);
    if amount == 0 {
        return Some(true);
    }
    if game.player(cx.seat).graveyard.len() < amount {
        return Some(false);
    }
    // Match XMage ExileTopCreatureCardOfGraveyardCost.java: getCards().stream().filter(isCreature).findFirst()
    let top = game
        .player(cx.seat)
        .graveyard
        .iter()
        .copied()
        .find(|&c| game.has_type(c, CardType::Creature));
    let Some(card) = top else {
        return Some(false);
    };
    game.move_to(card, Zone::Exile);
    Some(true)
}
