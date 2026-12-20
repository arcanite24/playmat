//! Licia, Sanguine Tribune: "This spell costs {1} less to cast for each 1 life you gained this turn. First strike,
//! lifelink. Pay 5 life: Put three +1/+1 counters on Licia. Activate only on your turn and only once each turn."

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] = &[Handler::cost(
    "LiciaSanguineTribune.LiciaSanguineTribuneCostReductionEffect",
    CostKind::Reduce,
    applies,
    reduce,
)
.in_any_zone()];

fn applies(_: &Game, cx: &StaticCx, of: &CostCx) -> bool {
    of.ability.is_none() && of.card == cx.source
}

fn reduce(game: &Game, cx: &StaticCx, _: &CostCx, cost: &mut ManaCost) {
    cost.generic = cost.generic.saturating_sub(game.player(cx.controller).life_gained.max(0) as u32);
}
