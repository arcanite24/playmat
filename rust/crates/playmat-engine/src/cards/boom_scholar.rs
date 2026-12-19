//! Boom Scholar: "Exhaust abilities of other permanents you control cost {2} less to activate.
//! Exhaust: {4}{R}{G}: Creatures and Vehicles you control gain trample until end of turn. Put two +1/+1 counters on
//! this creature."

use super::*;
use crate::card::{AbilityDef, ManaCost};

pub const HANDLERS: &[Handler] = &[Handler::cost(
    "BoomScholar.AbilitiesCostReductionControllerEffect",
    CostKind::Reduce,
    applies,
    reduce,
)
.args(&["one_of:filterExhaust", "int", "bool"])];

fn applies(_: &Game, cx: &StaticCx, of: &CostCx) -> bool {
    of.seat == cx.controller
        && matches!(of.ability, Some(AbilityDef::ExhaustAbility { .. }))
        && !(cx.arg_bool(2) && of.card == cx.source)
}

fn reduce(_: &Game, cx: &StaticCx, _: &CostCx, cost: &mut ManaCost) {
    cost.generic = cost.generic.saturating_sub(cx.arg_int(1).unwrap_or(1).max(0) as u32);
}
