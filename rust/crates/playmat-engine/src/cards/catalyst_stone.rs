//! Catalyst Stone: "Flashback costs you pay cost up to {2} less. Flashback costs your opponents pay cost {2} more."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::cost(
        "CatalystStone.CatalystStoneCostReductionEffect",
        CostKind::Reduce,
        applies_you,
        reduce_two,
    ),
    Handler::cost(
        "CatalystStone.CatalystStoneCostRaiseEffect",
        CostKind::Increase,
        applies_opp,
        increase_two,
    ),
];

fn applies_you(game: &Game, cx: &StaticCx, cost_cx: &CostCx) -> bool {
    cost_cx.ability.is_none() && cost_cx.seat == cx.controller && game.obj(cost_cx.card).flashback
}

fn reduce_two(_game: &Game, _cx: &StaticCx, _cost_cx: &CostCx, cost: &mut ManaCost) {
    cost.generic = cost.generic.saturating_sub(2);
}

fn applies_opp(game: &Game, cx: &StaticCx, cost_cx: &CostCx) -> bool {
    cost_cx.ability.is_none() && cost_cx.seat != cx.controller && game.obj(cost_cx.card).flashback
}

fn increase_two(_game: &Game, _cx: &StaticCx, _cost_cx: &CostCx, cost: &mut ManaCost) {
    cost.generic += 2;
}
