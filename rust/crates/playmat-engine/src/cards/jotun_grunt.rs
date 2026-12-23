//! Jotun Grunt: "Cumulative upkeep--Put two cards from a single graveyard on the bottom of their owner's library."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::pay_cost("JotunGrunt.JotunGruntCost", can_pay, pay)];

fn can_pay(game: &Game, _: &PayCostCx) -> bool {
    (0..game.seats()).any(|p| game.player(p).graveyard.len() >= 2)
}

fn pay(game: &mut Game, d: &mut dyn Decider, cx: &PayCostCx) -> Option<bool> {
    let eligible: Vec<ObjId> = (0..game.seats())
        .flat_map(|p| {
            let gy = &game.player(p).graveyard;
            if gy.len() >= 2 { gy.iter().copied().collect::<Vec<_>>() } else { Vec::new() }
        })
        .collect();
    if eligible.is_empty() {
        return Some(false);
    }
    let first = choose_cards(
        game,
        d,
        cx.seat,
        &eligible,
        &eligible,
        1,
        1,
        "Choose a first card from a graveyard to put on the bottom of its owner's library",
    )?;
    let Some(&c1) = first.first() else {
        return Some(false);
    };
    if game.obj(c1).zone != Zone::Graveyard {
        return Some(false);
    }
    let owner = game.obj(c1).owner;
    let rest: Vec<ObjId> = game.player(owner).graveyard.iter().copied().filter(|&c| c != c1).collect();
    if rest.is_empty() {
        return Some(false);
    }
    let second = choose_cards(
        game,
        d,
        cx.seat,
        &rest,
        &rest,
        1,
        1,
        "Choose a second card from that graveyard to put on the bottom of its owner's library",
    )?;
    let Some(&c2) = second.first() else {
        return Some(false);
    };
    if game.obj(c2).zone != Zone::Graveyard {
        return Some(false);
    }
    to_library(game, c1, false);
    to_library(game, c2, false);
    Some(true)
}
