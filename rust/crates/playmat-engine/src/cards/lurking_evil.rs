//! Lurking Evil: "Pay half your life, rounded up: Lurking Evil becomes a 4/4 Phyrexian Horror creature with flying."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::pay_cost(
    "LurkingEvil.LurkingEvilCost",
    can_pay,
    pay,
)];

fn can_pay(game: &Game, cx: &PayCostCx) -> bool {
    cx.seat < game.seats() && !game.player(cx.seat).lost
}

fn pay(game: &mut Game, d: &mut dyn Decider, cx: &PayCostCx) -> Option<bool> {
    if cx.seat >= game.seats() {
        return Some(false);
    }
    let current = game.player(cx.seat).life;
    let life_to_pay = (current + current % 2).max(0) / 2;
    if life_to_pay <= 0 {
        return Some(true);
    }
    let paid = pay_cost(game, d, cx.seat, cx.source, &CostDef::PayLifeCost { amount: life_to_pay });
    if d.stopped() {
        return None;
    }
    Some(paid)
}
