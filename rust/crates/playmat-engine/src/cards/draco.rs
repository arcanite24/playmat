//! Draco:
//! - "Domain - This spell costs {2} less to cast for each basic land type among lands you control."
//!   (`DracoCostReductionEffect`)
//! - "Domain - At the beginning of your upkeep, sacrifice Draco unless you pay {10}. This cost is reduced by {2}
//!   for each basic land type among lands you control." (`DracoSacrificeUnlessPaysEffect`)

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] = &[
    Handler::cost("Draco.DracoCostReductionEffect", CostKind::Reduce, applies_self, reduce_cost).in_any_zone(),
    Handler::effect("Draco.DracoSacrificeUnlessPaysEffect", upkeep_pay),
];

fn domain_count(game: &Game, seat: Seat) -> i32 {
    ["Plains", "Island", "Swamp", "Mountain", "Forest"]
        .iter()
        .filter(|&&t| {
            game.battlefield
                .iter()
                .any(|&id| game.obj(id).controller == seat && game.has_type(id, CardType::Land) && game.has_subtype(id, t))
        })
        .count() as i32
}

fn applies_self(_game: &Game, cx: &StaticCx, of: &CostCx) -> bool {
    of.ability.is_none() && of.card == cx.source
}

fn reduce_cost(game: &Game, cx: &StaticCx, _of: &CostCx, cost: &mut ManaCost) {
    let reduction = (2 * domain_count(game, cx.controller)).max(0) as u32;
    cost.generic = cost.generic.saturating_sub(reduction);
}

fn upkeep_pay(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let you = cx.controller();
    let src = cx.source_id();
    let count = (10 - 2 * domain_count(game, you)).max(0) as u32;
    let name = game.obj(src).name().to_string();
    let prompt = format!("Pay {{{count}}}? Or {name} will be sacrificed.");
    if choose_use(game, d, you, &prompt)? {
        let cost = ManaCost { generic: count, ..ManaCost::default() };
        if pay_mana(game, d, you, &cost) {
            return Some(());
        }
        if d.stopped() {
            return None;
        }
    }
    if cx.source_on_battlefield(game) {
        sacrifice(game, src);
    }
    Some(())
}
