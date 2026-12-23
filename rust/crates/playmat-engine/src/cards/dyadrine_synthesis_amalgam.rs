//! Dyadrine, Synthesis Amalgam: "Whenever you attack, you may remove a +1/+1 counter from each of two creatures you
//! control. If you do, draw a card and create a 2/2 colorless Robot artifact creature token."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::pay_cost(
    "DyadrineSynthesisAmalgam.DyadrineSynthesisAmalgamCost",
    can_pay,
    pay,
)
.filters(&["StaticFilters.FILTER_CONTROLLED_CREATURE"])];

fn candidates(game: &Game, cx: &PayCostCx) -> Vec<ObjId> {
    let Some(filter) = cx.filters.first() else {
        return Vec::new();
    };
    game.battlefield
        .iter()
        .copied()
        .filter(|&id| {
            game.filter_matches(filter, cx.seat, Some(cx.source), id) && game.obj(id).counter("+1/+1") > 0
        })
        .collect()
}

fn can_pay(game: &Game, cx: &PayCostCx) -> bool {
    candidates(game, cx).len() >= 2
}

fn pay(game: &mut Game, d: &mut dyn Decider, cx: &PayCostCx) -> Option<bool> {
    let objs = candidates(game, cx);
    if objs.len() < 2 {
        return Some(false);
    }
    let chosen = pick_objects(game, d, cx.seat, &objs, 2, 2)?;
    if chosen.len() < 2 {
        return Some(false);
    }
    for target in chosen {
        if game.obj(target).zone == Zone::Battlefield {
            if let Some(c) = game.obj_mut(target).counters.iter_mut().find(|(n, _)| n == "+1/+1") {
                if c.1 > 0 {
                    c.1 -= 1;
                }
            }
            game.obj_mut(target).counters.retain(|(_, k)| *k > 0);
        }
    }
    Some(true)
}
