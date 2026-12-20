//! Power Artifact: "Enchant artifact. Enchanted artifact's activated abilities cost {2} less to activate. This effect
//! can't reduce the mana in that cost to less than one mana."

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] = &[Handler::cost(
    "PowerArtifact.PowerArtifactCostModificationEffect",
    CostKind::Reduce,
    of_enchanted,
    up_to_two,
)];

fn of_enchanted(game: &Game, cx: &StaticCx, of: &CostCx) -> bool {
    of.ability.is_some() && game.attached(cx.source) == Some(of.card)
}

/// `CardUtil.calculateActualPossibleGenericManaReduction(mana, 2, 1)`: up to two generic, leaving at least one mana.
fn up_to_two(_: &Game, _: &StaticCx, _: &CostCx, cost: &mut ManaCost) {
    let non_generic = cost.mana_value().saturating_sub(cost.generic);
    let keep = 1u32.saturating_sub(non_generic);
    let can = cost.generic.saturating_sub(keep).min(2);
    cost.generic -= can;
}
