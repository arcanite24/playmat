//! Fateful Tempest: "Council's dilemma: Starting with you, each player votes for past or present. You mill a card
//! for each past vote, then Fateful Tempest deals damage to each opponent equal to the total mana value of cards
//! milled this way. Exile the top card of your library for each present vote. Until the end of your next turn, you
//! may play the exiled cards."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("FatefulTempest.FatefulTempestEffect", apply)];

/// Runs the two-choice council's dilemma vote starting with the controller (true = Past, false = Present).
/// Mills and damages each opponent for past votes, then exiles cards playable until end of next turn for present votes.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let src = cx.source_id();
    let n = game.seats();
    let seats: Vec<Seat> = (0..n).map(|i| (controller + i) % n).filter(|&s| !game.player(s).lost).collect();
    let mut past_votes = 0usize;
    let mut present_votes = 0usize;
    for seat in seats {
        let vote = ask_choice_bool(
            game,
            d,
            seat,
            "Past (mill and deal damage) or Present (exile and play this turn)?".into(),
            "Past (mill and deal damage)",
            "Present (exile and play this turn)",
        )?;
        if vote {
            past_votes += 1;
            if log::kept(game) {
                log::inform(game, format!("{} voted for Past (mill and deal damage)", log::player(seat)));
            }
        } else {
            present_votes += 1;
            if log::kept(game) {
                log::inform(game, format!("{} voted for Present (exile and play this turn)", log::player(seat)));
            }
        }
    }

    if past_votes > 0 {
        let milled: Vec<ObjId> = game.player(controller).library.iter().take(past_votes).copied().collect();
        note(game, EventKind::Milled, Some(controller), None, None, milled.len() as i32);
        let mut total_mv = 0i32;
        for c in milled {
            total_mv += game.obj(c).def.mana_value() as i32;
            game.move_to(c, Zone::Graveyard);
        }
        if total_mv > 0 {
            for opp in game.opponents_of(controller) {
                deal_damage(game, src, Target::Player(opp), total_mv, false);
            }
        }
    }

    if present_votes > 0 {
        let top: Vec<ObjId> = game.player(controller).library.iter().take(present_votes).copied().collect();
        let until = if game.active == Some(controller) {
            game.turn + game.seats() as u32
        } else {
            game.turn + 1
        };
        for c in top {
            game.move_to(c, Zone::Exile);
            if game.obj(c).zone == Zone::Exile {
                let o = game.obj_mut(c);
                o.may_play = Some((controller, until));
                o.may_play_end_step = false;
                o.may_play_while = None;
            }
        }
    }

    Some(())
}
