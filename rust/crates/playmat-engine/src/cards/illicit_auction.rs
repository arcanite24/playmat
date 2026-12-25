//! Illicit Auction: "Each player may bid life for control of target creature. You start the bidding with a bid of 0.
//! In turn order, each player may top the high bid. The bidding ends if the high bid stands. The high bidder loses
//! life equal to the high bid and gains control of the creature."

use super::*;
use crate::state::{ControlChange, ControlUntil};

pub const HANDLERS: &[Handler] = &[Handler::effect("IllicitAuction.IllicitAuctionEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let seats = game.seats();
    let mut winner = you;
    let mut high_bid: i32 = 0;
    if log::kept(game) {
        log::inform(game, format!("{} has bet 0 life", log::player(winner)));
    }
    let mut idx = (you + 1) % seats;
    while idx != winner {
        if !game.player(idx).lost {
            let msg = format!("{} has bet {high_bid} life. Top the bid?", log::player(winner));
            if choose_use(game, d, idx, &msg)? {
                let q = Query::Amount { min: high_bid + 1, max: i32::MAX };
                let new_bid = loop {
                    match ask(game, d, idx, &q) {
                        Answer::Int(n) => break n,
                        Answer::Bool(false) => break high_bid,
                        Answer::Stop => return None,
                        _ => {}
                    }
                    if d.stopped() {
                        return None;
                    }
                };
                if new_bid > high_bid {
                    high_bid = new_bid;
                    winner = idx;
                    if log::kept(game) {
                        log::inform(game, format!("{} bet {new_bid} life", log::player(idx)));
                    }
                }
            }
        }
        idx = (idx + 1) % seats;
    }
    if log::kept(game) {
        log::inform(game, format!("{} won the auction with a bid of {high_bid} life", log::player(winner)));
    }
    if high_bid > 0 {
        lose_life(game, winner, high_bid);
    }
    if game.obj(target).zone == Zone::Battlefield {
        let zcc = game.obj(target).zcc;
        let before = game.obj(target).controller;
        game.control_changes.push(ControlChange { target, zcc, to: winner, before, until: ControlUntil::Forever });
        if before != winner {
            set_controller(game, target, winner);
        }
        refresh_control(game);
    }
    Some(())
}
