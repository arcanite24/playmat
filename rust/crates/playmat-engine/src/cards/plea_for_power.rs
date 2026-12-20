//! Plea for Power: "Will of the council - Starting with you, each player votes for time or knowledge. If time gets
//! more votes, take an extra turn after this one. If knowledge gets more votes or the vote is tied, draw three cards."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PleaForPower.PleaForPowerEffect", apply)];

/// Runs a two-choice vote between time (extra turn) and knowledge (draw three cards).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let seats = game.seats();
    let mut time_votes = 0usize;
    let mut knowledge_votes = 0usize;
    for k in 0..seats {
        let p = (controller + k) % seats;
        if game.player(p).lost {
            continue;
        }
        let vote_time =
            ask_choice_bool(game, d, p, "Vote for time or knowledge".into(), "Time (extra turn)", "Knowledge (draw 3 cards)")?;
        if vote_time {
            time_votes += 1;
            log::inform(game, format!("{} voted for Time (extra turn)", log::player(p)));
        } else {
            knowledge_votes += 1;
            log::inform(game, format!("{} voted for Knowledge (draw 3 cards)", log::player(p)));
        }
    }
    if time_votes > knowledge_votes {
        game.extra_turns.push(controller);
    } else {
        draw(game, controller, 3);
    }
    Some(())
}
