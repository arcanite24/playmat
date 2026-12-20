//! Grim Reaper's Sprint: "Morbid: This spell costs {3} less to cast if a creature died this turn. Enchant creature.
//! When Grim Reaper's Sprint enters the battlefield, untap each creature you control. If it's your main phase, there
//! is an additional combat phase after this phase. Enchanted creature gets +2/+2 and has haste."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::cost(
    "GrimReapersSprint.GrimReapersSprintCostModificationEffect",
    CostKind::Reduce,
    applies,
    reduce,
)
.in_any_zone()];

fn applies(game: &Game, cx: &StaticCx, of: &CostCx) -> bool {
    of.ability.is_none() && of.card == cx.source && game.creatures_died > 0
}

fn reduce(_: &Game, _: &StaticCx, _: &CostCx, cost: &mut ManaCost) {
    cost.generic = cost.generic.saturating_sub(3);
}
