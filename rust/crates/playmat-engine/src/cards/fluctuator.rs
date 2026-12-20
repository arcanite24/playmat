//! Fluctuator: "Cycling abilities you activate cost up to {2} less to activate."

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] =
    &[Handler::cost("Fluctuator.FluctuatorEffect", CostKind::Reduce, applies, reduce)];

fn applies(_: &Game, cx: &StaticCx, of: &CostCx) -> bool {
    of.seat == cx.controller
        && of.ability.is_some_and(|a| matches!(a, AbilityDef::CyclingAbility { .. }))
}

/// Up to {2} off the generic mana
fn reduce(_: &Game, _: &StaticCx, _: &CostCx, cost: &mut ManaCost) {
    cost.generic = cost.generic.saturating_sub(2);
}
