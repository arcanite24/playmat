//! Zuko, Conflicted: "At the beginning of your first main phase, choose one that hasn't been chosen and you lose
//! 2 life - Draw a card; Put a +1/+1 counter on Zuko; Add {R}; Exile Zuko, then return him to the battlefield under
//! an opponent's control."

use super::*;
use crate::card::PutCards;

pub const HANDLERS: &[Handler] = &[Handler::effect("ZukoConflicted.ZukoConflictedEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    game.move_to(src, Zone::Exile);
    let opps: Vec<Seat> = game.opponents_of(you);
    if opps.is_empty() {
        return Some(());
    }
    let chosen_opp = if opps.len() == 1 {
        opps[0]
    } else {
        let q = Query::Target { players: opps.clone(), objs: Vec::new(), required: true };
        loop {
            match ask(game, d, you, &q) {
                Answer::Player(p) if opps.contains(&p) => break p,
                Answer::Stop => return None,
                _ => {}
            }
            if d.stopped() {
                return None;
            }
        }
    };
    if game.obj(src).zone == Zone::Exile && !put_cards(game, d, chosen_opp, &[src], PutCards::Battlefield) {
        return None;
    }
    Some(())
}
