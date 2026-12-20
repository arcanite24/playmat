//! Locket of Yesterdays: "Spells you cast cost {1} less to cast for each card with the same name as that spell in
//! your graveyard."

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] = &[Handler::cost(
    "LocketOfYesterdays.LocketOfYesterdaysCostReductionEffect",
    CostKind::Reduce,
    your_spell,
    reduce,
)];

/// Cards in the controller's graveyard sharing the cast spell's name (excluding the spell card itself while checking
/// playability from the graveyard, since CR 601.2a moves it to the stack before costs are determined).
fn same_name_count(game: &Game, cx: &StaticCx, of: &CostCx) -> u32 {
    let name = of.face.name.as_str();
    if name.is_empty() {
        return 0;
    }
    game.player(cx.controller)
        .graveyard
        .iter()
        .filter(|&&id| id != of.card && game.obj(id).name() == name)
        .count() as u32
}

/// `SpellAbility` you control while Locket of Yesterdays is on the battlefield
fn your_spell(game: &Game, cx: &StaticCx, of: &CostCx) -> bool {
    game.obj(cx.source).zone == Zone::Battlefield
        && of.ability.is_none()
        && of.seat == cx.controller
        && same_name_count(game, cx, of) > 0
}

/// `CardUtil.adjustCost(spellAbility, amount)`
fn reduce(game: &Game, cx: &StaticCx, of: &CostCx, cost: &mut ManaCost) {
    cost.generic = cost.generic.saturating_sub(same_name_count(game, cx, of));
}
