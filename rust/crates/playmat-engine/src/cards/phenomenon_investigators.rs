//! Phenomenon Investigators: "Doubt: At the beginning of your end step, you may return a nonland permanent you own
//! to your hand. If you do, draw a card."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::pay_cost("PhenomenonInvestigators.PhenomenonInvestigatorsReturnCost", can_pay, pay)];

fn candidates(game: &Game, cx: &PayCostCx) -> Vec<ObjId> {
    game.battlefield
        .iter()
        .copied()
        .filter(|&id| !game.has_type(id, CardType::Land) && game.obj(id).owner == cx.seat)
        .collect()
}

fn can_pay(game: &Game, cx: &PayCostCx) -> bool {
    !candidates(game, cx).is_empty()
}

fn pay(game: &mut Game, d: &mut dyn Decider, cx: &PayCostCx) -> Option<bool> {
    let objs = candidates(game, cx);
    if objs.is_empty() {
        return Some(false);
    }
    let chosen = pick_objects(game, d, cx.seat, &objs, 1, 1)?;
    let Some(&target) = chosen.first() else {
        return Some(false);
    };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(false);
    }
    game.move_to(target, Zone::Hand);
    Some(true)
}
