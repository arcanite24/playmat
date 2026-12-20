//! Herald of War: "Flying. Whenever Herald of War attacks, put a +1/+1 counter on it. Angel spells and Human
//! spells you cast cost {1} less to cast for each +1/+1 counter on Herald of War."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::cost("HeraldOfWar.HeraldOfWarCostReductionEffect", CostKind::Reduce, applies, reduce)];

fn applies(game: &Game, cx: &StaticCx, of: &CostCx) -> bool {
    if of.ability.is_some() || of.seat != cx.controller {
        return false;
    }
    if of.face.all_creature_types || of.face.subtypes.iter().any(|s| s == "Angel" || s == "Human") {
        return true;
    }
    std::ptr::eq(of.face, &*game.obj(of.card).def)
        && (game.has_subtype(of.card, "Angel") || game.has_subtype(of.card, "Human"))
}

fn reduce(game: &Game, cx: &StaticCx, _: &CostCx, cost: &mut ManaCost) {
    let n = game.obj(cx.source).counter("+1/+1").max(0) as u32;
    cost.generic = cost.generic.saturating_sub(n);
}
