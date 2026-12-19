//! Expropriate: "Council's dilemma: Starting with you, each player votes for time or money. For each time vote,
//! take an extra turn after this one. For each money vote, choose a permanent owned by the voter and gain control of
//! it. Exile Expropriate."

use super::*;
use crate::state::{ControlChange, ControlUntil};

pub const HANDLERS: &[Handler] = &[Handler::effect("Expropriate.ExpropriateEffect", apply)];

const TIME: &str = "Time (extra turn)";
const MONEY: &str = "Money (gain control)";

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let seats = game.seats();
    let mut time_votes = 0usize;
    let mut money_votes: Vec<(Seat, usize)> = Vec::new();
    for offset in 0..seats {
        let voter = (controller + offset) % seats;
        if game.player(voter).lost {
            continue;
        }
        let vote_time = choose_use(game, d, voter, &format!("Vote, step {} of {}", offset + 1, seats))?;
        let pick = if vote_time { TIME } else { MONEY };
        if log::kept(game) {
            log::inform(game, format!("{} votes for {}", log::player(voter), pick));
        }
        if vote_time {
            time_votes += 1;
        } else if let Some((_, count)) = money_votes.iter_mut().find(|(s, _)| *s == voter) {
            *count += 1;
        } else {
            money_votes.push((voter, 1));
        }
    }
    for _ in 0..time_votes {
        game.extra_turns.push(controller);
    }
    if money_votes.is_empty() {
        return Some(());
    }
    let mut to_steal = Vec::new();
    for (voter, votes) in money_votes {
        let pool: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&p| game.obj(p).controller == voter)
            .collect();
        let count = pool.len().min(votes);
        if count == 0 {
            continue;
        }
        let chosen = choose_cards(game, d, controller, &pool, &pool, count, count, "")?;
        for p in chosen {
            if game.obj(p).zone == Zone::Battlefield {
                to_steal.push(p);
            }
        }
    }
    for p in to_steal {
        if game.obj(p).zone != Zone::Battlefield {
            continue;
        }
        let before = game.obj(p).controller;
        let zcc = game.obj(p).zcc;
        game.control_changes.push(ControlChange {
            target: p,
            zcc,
            to: controller,
            before,
            until: ControlUntil::Forever,
        });
        if before != controller {
            set_controller(game, p, controller);
        }
    }
    Some(())
}
