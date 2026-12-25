//! Jotun Grunt: "Cumulative upkeep--Put two cards from a single graveyard on the bottom of their owner's library."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::pay_cost("JotunGrunt.JotunGruntCost", can_pay, pay)];

fn can_pay(game: &Game, _: &PayCostCx) -> bool {
    (0..game.seats()).any(|p| game.player(p).graveyard.len() >= 2)
}

fn pay(game: &mut Game, d: &mut dyn Decider, cx: &PayCostCx) -> Option<bool> {
    let all_gy: Vec<ObjId> = (0..game.seats()).flat_map(|p| game.player(p).graveyard.iter().copied()).collect();
    let eligible: Vec<ObjId> = (0..game.seats())
        .flat_map(|p| {
            let gy = &game.player(p).graveyard;
            if gy.len() >= 2 { gy.to_vec() } else { Vec::new() }
        })
        .collect();
    if eligible.is_empty() {
        return Some(false);
    }
    // Java's `TargetCardInASingleGraveyard(2, 2)` auto-chooses both cards only when exactly 2 total cards
    // exist across all graveyards; once card 1 is picked, `possibleTargets` still sees other graveyards when
    // `all_gy.len() > 2`, so card 2 is not auto-chosen.
    if eligible.len() == 2 && all_gy.len() == 2 && !game.player(cx.seat).auto_target_off {
        let (c1, c2) = (eligible[0], eligible[1]);
        if game.obj(c1).zone != Zone::Graveyard || game.obj(c2).zone != Zone::Graveyard {
            return Some(false);
        }
        to_library(game, c1, false);
        to_library(game, c2, false);
        return Some(true);
    }
    let mut chosen: Vec<ObjId> = Vec::new();
    while chosen.len() < 2 {
        let left: Vec<ObjId> = if let Some(&first) = chosen.first() {
            let owner = game.obj(first).owner;
            game.player(owner).graveyard.iter().copied().filter(|&c| c != first).collect()
        } else {
            eligible.clone()
        };
        if left.is_empty() {
            return Some(false);
        }
        let prev_progress = game.target_progress.take();
        game.target_progress = Some(crate::state::TargetProgress {
            chosen_players: Vec::new(),
            chosen_objs: chosen.clone(),
            can_done: false,
        });
        let ans = ask(game, d, cx.seat, &Query::Cards { objs: left.clone(), required: true });
        game.target_progress = prev_progress;
        match ans {
            Answer::Obj(o) if chosen.contains(&o) => chosen.retain(|c| *c != o),
            Answer::Obj(o) if left.contains(&o) => chosen.push(o),
            Answer::Stop => return None,
            Answer::Bool(false) => return Some(false),
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    }
    let (c1, c2) = (chosen[0], chosen[1]);
    if game.obj(c1).zone != Zone::Graveyard || game.obj(c2).zone != Zone::Graveyard {
        return Some(false);
    }
    to_library(game, c1, false);
    to_library(game, c2, false);
    Some(true)
}
