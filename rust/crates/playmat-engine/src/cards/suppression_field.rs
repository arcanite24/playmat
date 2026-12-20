//! Suppression Field: "Activated abilities cost {2} more to activate unless they're mana abilities."

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] =
    &[Handler::cost("SuppressionField.SuppressionFieldCostReductionEffect", CostKind::Increase, applies, more)];

/// Non-mana activated abilities.
fn applies(_game: &Game, _cx: &StaticCx, of: &CostCx) -> bool {
    of.ability.is_some_and(|a| a.mana().is_none())
}

fn more(_: &Game, _: &StaticCx, _: &CostCx, cost: &mut ManaCost) {
    cost.generic += 2;
}
