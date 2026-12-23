//! Luke Skywalker: "Remove all +1/+1 counters from Luke Skywalker: Luke gains hexproof until end of turn.
//! Activate this ability only if at least one +1/+1 counter is removed this way."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::pay_cost("LukeSkywalker.LukeSkywalkerCost", can_pay, pay)];

fn can_pay(game: &Game, cx: &PayCostCx) -> bool {
    let o = game.obj(cx.source);
    o.zone == Zone::Battlefield && o.counter("+1/+1") > 0
}

fn pay(game: &mut Game, _d: &mut dyn Decider, cx: &PayCostCx) -> Option<bool> {
    let o = game.obj(cx.source);
    if o.zone != Zone::Battlefield {
        return Some(false);
    }
    let count = o.counter("+1/+1");
    if count <= 0 {
        return Some(false);
    }
    game.obj_mut(cx.source).counters.retain(|(name, _)| name != "+1/+1");
    Some(true)
}
