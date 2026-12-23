//! Sheltering Ancient: "Cumulative upkeep - Put a +1/+1 counter on a creature an opponent controls."
//! (`ShelteringAncientCost`)

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::pay_cost(
    "ShelteringAncient.ShelteringAncientCost",
    can_pay,
    pay,
)];

fn opponents_creatures(game: &Game, seat: Seat) -> Vec<ObjId> {
    game.battlefield
        .iter()
        .copied()
        .filter(|&id| game.obj(id).controller != seat && game.has_type(id, CardType::Creature))
        .collect()
}

fn can_pay(game: &Game, cx: &PayCostCx) -> bool {
    !opponents_creatures(game, cx.seat).is_empty()
}

fn pay(game: &mut Game, d: &mut dyn Decider, cx: &PayCostCx) -> Option<bool> {
    let cands = opponents_creatures(game, cx.seat);
    if cands.is_empty() {
        return Some(false);
    }
    let chosen = choose_cards(
        game,
        d,
        cx.seat,
        &cands,
        &cands,
        1,
        1,
        "Put a +1/+1 counter on a creature an opponent controls",
    )?;
    let Some(&id) = chosen.first() else { return Some(false) };
    add_counters_by(game, id, "+1/+1", 1, Some(cx.seat));
    Some(true)
}
