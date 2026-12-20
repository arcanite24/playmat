//! Heartstone: "Activated abilities of creatures cost {1} less to activate. This effect can't reduce the mana in that
//! cost to less than one mana."

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] = &[Handler::cost("Heartstone.HeartstoneEffect", CostKind::Reduce, applies, reduce)];

fn applies(game: &Game, cx: &StaticCx, of: &CostCx) -> bool {
    game.obj(cx.source).zone == Zone::Battlefield
        && of.ability.is_some()
        && game.obj(of.card).zone == Zone::Battlefield
        && game.has_type(of.card, CardType::Creature)
}

/// Reduces generic mana by `{1}`, leaving at least one mana in the cost
/// (`CardUtil.calculateActualPossibleGenericManaReduction(mana, 1, 1)`).
fn reduce(_: &Game, _: &StaticCx, _: &CostCx, cost: &mut ManaCost) {
    let non_generic = cost.mana_value().saturating_sub(cost.generic);
    let keep = 1u32.saturating_sub(non_generic);
    let can = cost.generic.saturating_sub(keep).min(1);
    cost.generic -= can;
}
