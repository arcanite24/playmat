//! Skeleton Scavengers: "Skeleton Scavengers enters with a +1/+1 counter on it. Pay {1} for each +1/+1 counter on
//! Skeleton Scavengers: Regenerate Skeleton Scavengers. When it regenerates this way, put a +1/+1 counter on it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::pay_cost(
    "SkeletonScavengers.DynamicValueGenericManaCost",
    can_pay_cost_fn,
    pay_cost_fn,
)];

fn dynamic_cost(game: &Game, source: ObjId) -> ManaCost {
    let n = game.obj(source).counter("+1/+1").max(0);
    ManaCost::parse(&format!("{{{n}}}")).unwrap_or_default()
}

fn can_pay_cost_fn(game: &Game, cx: &PayCostCx) -> bool {
    let cost = dynamic_cost(game, cx.source);
    cost.mana_value() == 0 || can_pay(game, cx.seat, &cost)
}

fn pay_cost_fn(game: &mut Game, d: &mut dyn Decider, cx: &PayCostCx) -> Option<bool> {
    let cost = dynamic_cost(game, cx.source);
    if cost.mana_value() == 0 {
        return Some(true);
    }
    let paid = pay_mana(game, d, cx.seat, &cost);
    if d.stopped() {
        return None;
    }
    Some(paid)
}
