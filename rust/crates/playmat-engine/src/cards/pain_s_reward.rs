//! Pain's Reward: "Each player may bid life. You start the bidding with a bid of any number. In turn order, each player
//! may top the high bid. The bidding ends if the high bid stands. The high bidder loses life equal to the high bid and
//! draws four cards."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PainsReward.PainsRewardEffect", apply)];

fn ask_bid(game: &mut Game, d: &mut dyn Decider, seat: Seat, min: i32) -> Option<i32> {
    let q = Query::Amount { min, max: i32::MAX };
    loop {
        match ask(game, d, seat, &q) {
            Answer::Int(n) => return Some(n.max(min)),
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    }
}

/// Runs the life auction in turn order starting with the controller; the high bidder loses that much life and draws
/// four cards.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let seats = game.seats();
    if seats == 0 {
        return Some(());
    }
    let mut winner = you;
    let mut high_bid = ask_bid(game, d, you, 0)?;
    if log::kept(game) {
        log::inform(game, format!("{} has bet {} lifes", log::player(winner), high_bid));
    }
    let mut idx = (you + 1) % seats;
    loop {
        if idx == winner {
            break;
        }
        if !game.player(idx).lost {
            let plural = if high_bid > 1 { "s" } else { "" };
            let prompt = format!("{} has bet {} life{plural}. Top the bid?", log::player(winner), high_bid);
            if choose_use(game, d, idx, &prompt)? {
                let min_next = high_bid.saturating_add(1);
                let new_bid = ask_bid(game, d, idx, min_next)?;
                if new_bid > high_bid {
                    high_bid = new_bid;
                    winner = idx;
                    if log::kept(game) {
                        let p = if new_bid > 1 { "s" } else { "" };
                        log::inform(game, format!("{} bet {} life{p}", log::player(idx), new_bid));
                    }
                }
            }
        }
        idx = (idx + 1) % seats;
    }
    if log::kept(game) {
        let plural = if high_bid > 1 { "s" } else { "" };
        log::inform(game, format!("{} won the auction with a bid of {} life{plural}", log::player(winner), high_bid));
    }
    lose_life_by(game, winner, high_bid, Some(src), false);
    draw(game, winner, 4);
    Some(())
}
