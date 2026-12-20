//! `GetPoisonCountersCost`: get `amount` poison counters.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::pay_cost("GetPoisonCountersCost", can_pay, pay)];

fn parse_amount(cx: &PayCostCx) -> Option<i32> {
    cx.args.first()?.trim().parse::<i32>().ok()
}

fn can_pay(game: &Game, cx: &PayCostCx) -> bool {
    cx.seat < game.seats() && !game.player(cx.seat).lost && parse_amount(cx).is_some()
}

fn pay(game: &mut Game, _d: &mut dyn Decider, cx: &PayCostCx) -> Option<bool> {
    let Some(amount) = parse_amount(cx) else {
        return Some(false);
    };
    let before = poison(game, cx.seat);
    add_poison(game, cx.seat, amount);
    Some(amount <= 0 || poison(game, cx.seat) > before)
}
