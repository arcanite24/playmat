//! `DealDamageToControllerSourceCost`: has the source deal a fixed amount of noncombat damage
//! to the paying controller. Only supports the integer constructor overload (e.g. `new DealDamageToControllerSourceCost(2)`).

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::pay_cost("DealDamageToControllerSourceCost", can_pay, pay)];

fn parse_amount(cx: &PayCostCx) -> Option<i32> {
    if cx.args.len() != 1 {
        return None;
    }
    cx.args[0].trim().parse::<i32>().ok()
}

fn can_pay(game: &Game, cx: &PayCostCx) -> bool {
    cx.seat < game.seats() && parse_amount(cx).is_some()
}

fn pay(game: &mut Game, _d: &mut dyn Decider, cx: &PayCostCx) -> Option<bool> {
    let Some(damage_to_deal) = parse_amount(cx) else {
        return Some(false);
    };
    if cx.seat >= game.seats() {
        return Some(false);
    }
    if damage_to_deal <= 0 {
        return Some(damage_to_deal == 0);
    }
    let dealt = deal_damage(game, cx.source, Target::Player(cx.seat), damage_to_deal, false);
    Some(dealt > 0)
}
