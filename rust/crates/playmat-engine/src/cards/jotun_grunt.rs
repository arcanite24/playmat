//! Jotun Grunt: "Cumulative upkeep--Put two cards from a single graveyard on the bottom of their owner's library."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::pay_cost("JotunGrunt.JotunGruntCost", can_pay, pay)];

fn can_pay(game: &Game, _: &PayCostCx) -> bool {
    // XMage's `TargetCardInASingleGraveyard` inside `JotunGruntCost` checks `source.getFirstTarget()` (which is
    // null on `CumulativeUpkeepAbility`), so `possibleTargets` spans all living players' graveyards.
    (0..game.seats()).filter(|&p| !game.player(p).lost).map(|p| game.player(p).graveyard.len()).sum::<usize>() >= 2
}

fn pay(game: &mut Game, d: &mut dyn Decider, cx: &PayCostCx) -> Option<bool> {
    let n = game.seats();
    let all_gy: Vec<ObjId> = (0..n)
        .map(|i| (cx.seat + i) % n)
        .filter(|&p| !game.player(p).lost)
        .flat_map(|p| game.player(p).graveyard.iter().copied())
        .collect();
    if all_gy.len() < 2 {
        return Some(false);
    }
    let chosen = choose_cards_with(game, d, cx.seat, &all_gy, &all_gy, 2, 2, "", true)?;
    if chosen.len() < 2 {
        return Some(false);
    }
    let (c1, c2) = (chosen[0], chosen[1]);
    if game.obj(c1).zone != Zone::Graveyard || game.obj(c2).zone != Zone::Graveyard {
        return Some(false);
    }
    to_library(game, c1, false);
    to_library(game, c2, false);
    Some(true)
}
