//! Defense Grid: "Each spell costs {3} more to cast except during its controller's turn."

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] = &[Handler::cost(
    "DefenseGrid.DefenseGridCostModificationEffect",
    CostKind::Increase,
    not_controllers_turn,
    three_more,
)];

/// A spell being cast on a turn other than its controller's
fn not_controllers_turn(game: &Game, _cx: &StaticCx, of: &CostCx) -> bool {
    of.ability.is_none() && game.active != Some(of.seat)
}

fn three_more(_: &Game, _: &StaticCx, _: &CostCx, cost: &mut ManaCost) {
    cost.generic += 3;
}
