//! Phyrexian Dreadnought: "Trample. When Phyrexian Dreadnought enters the battlefield, sacrifice it unless you
//! sacrifice any number of creatures with total power 12 or greater."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::pay_cost("PhyrexianDreadnought.PhyrexianDreadnoughtSacrificeCost", can_pay, pay)];

fn candidates(game: &Game, seat: Seat) -> Vec<ObjId> {
    game.battlefield
        .iter()
        .copied()
        .filter(|&id| {
            let o = game.obj(id);
            o.controller == seat && !o.phased_out && game.has_type(id, CardType::Creature)
        })
        .collect()
}

fn can_pay(game: &Game, cx: &PayCostCx) -> bool {
    let total: i32 = candidates(game, cx.seat).into_iter().map(|id| game.power_toughness(id).0).sum();
    total >= 12
}

fn pay(game: &mut Game, d: &mut dyn Decider, cx: &PayCostCx) -> Option<bool> {
    let cand = candidates(game, cx.seat);
    let total: i32 = cand.iter().copied().map(|id| game.power_toughness(id).0).sum();
    if total < 12 {
        return Some(false);
    }
    let chosen = pick_objects(game, d, cx.seat, &cand, 0, cand.len())?;
    let mut sum_power = 0;
    for id in chosen {
        if game.obj(id).zone == Zone::Battlefield {
            let power = game.power_toughness(id).0;
            sacrifice(game, id);
            sum_power += power;
        }
    }
    if log::kept(game) {
        log::inform(game, format!("Sacrificed creatures with total power of {sum_power}"));
    }
    Some(sum_power >= 12)
}
