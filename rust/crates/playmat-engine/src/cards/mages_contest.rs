//! Mages' Contest: "You and target spell's controller bid life. You start the bidding with a bid of 1. In turn order,
//! each player may top the high bid. The bidding ends if the high bid stands. The high bidder loses life equal to the
//! high bid. If you win the bidding, counter that spell."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MagesContest.MagesContestEffect", apply)];

/// Runs the life-bidding loop between the controller and the target spell's controller; the high bidder loses life
/// equal to the high bid, and if the controller wins, the spell is countered.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(spell) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(spell).zone != Zone::Stack {
        return Some(());
    }
    let you = cx.controller();
    let spell_ctrl = game.obj(spell).controller;
    let mut high_bid = 1i32;
    if log::kept(game) {
        log::inform(game, format!("{} has bet {} life", log::player(you), high_bid));
    }
    let mut winner = you;
    let mut current = spell_ctrl;
    loop {
        if !game.player(current).lost {
            let msg = format!("{} has bet {} life. Top the bid?", log::player(winner), high_bid);
            let new_bid = if choose_use(game, d, current, &msg)? {
                let q = Query::Amount { min: high_bid + 1, max: i32::MAX };
                loop {
                    match ask(game, d, current, &q) {
                        Answer::Int(n) if n > high_bid => break n,
                        Answer::Stop => return None,
                        _ => {}
                    }
                    if d.stopped() {
                        return None;
                    }
                }
            } else {
                0
            };
            if new_bid > high_bid {
                high_bid = new_bid;
                winner = current;
                if log::kept(game) {
                    log::inform(game, format!("{} has bet {} life", log::player(current), new_bid));
                }
                current = if winner == you { spell_ctrl } else { you };
            } else {
                break;
            }
        }
        if game.player(you).lost || game.player(spell_ctrl).lost || current == winner {
            break;
        }
    }
    if log::kept(game) {
        log::inform(
            game,
            format!("{} has won the contest with a high bid of {} life", log::player(winner), high_bid),
        );
    }
    lose_life(game, winner, high_bid);
    if winner == you && game.obj(spell).zone == Zone::Stack && !cant_be_countered(game, spell) {
        note_countered(game, spell, cx.source_id(), you);
        Arc::make_mut(&mut game.stack).retain(|i| i.card != spell || i.ability.is_some() || i.delayed.is_some());
        game.move_to(spell, Zone::Graveyard);
    }
    Some(())
}
