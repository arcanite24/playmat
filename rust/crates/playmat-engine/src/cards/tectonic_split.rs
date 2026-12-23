//! Tectonic Split: "As an additional cost to cast this spell, sacrifice half the lands you control, rounded up."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::pay_cost(
    "TectonicSplit.TectonicSplitCost",
    can_pay,
    pay,
)];

fn controlled_lands(game: &Game, seat: Seat) -> Vec<ObjId> {
    game.battlefield
        .iter()
        .copied()
        .filter(|&id| game.obj(id).controller == seat && game.has_type(id, CardType::Land))
        .collect()
}

fn can_pay(game: &Game, cx: &PayCostCx) -> bool {
    if cx.seat >= game.seats() {
        return false;
    }
    let lands = controlled_lands(game, cx.seat);
    let can_sac = lands.len();
    2 * can_sac >= lands.len()
}

fn pay(game: &mut Game, d: &mut dyn Decider, cx: &PayCostCx) -> Option<bool> {
    if cx.seat >= game.seats() {
        return Some(false);
    }
    let lands = controlled_lands(game, cx.seat);
    let count = lands.len().div_ceil(2);
    if count == 0 {
        return Some(true);
    }
    let chosen = choose_cards(game, d, cx.seat, &lands, &lands, count, count, "land to sacrifice")?;
    if chosen.len() < count {
        return Some(false);
    }
    for id in chosen {
        sacrifice(game, id);
    }
    Some(true)
}
