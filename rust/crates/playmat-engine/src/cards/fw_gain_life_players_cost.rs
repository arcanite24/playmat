//! `GainLifePlayersCost`: each other player gains the specified amount of life (cannot be paid if any cannot gain life).

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::pay_cost("GainLifePlayersCost", can_pay, pay)];

fn player_can_gain_life(game: &Game, seat: Seat) -> bool {
    !game.player(seat).cant_gain_life
        && game.no_lifegain_turn != Some(game.turn)
        && !game.any_static(|g, src, e| {
            matches!(e, EffectDef::CantGainLifeAllEffect)
                || matches!(e, EffectDef::CantGainLifeOpponentsEffect) && g.obj(src).controller != seat
        })
        && !super::cant_gain_life(game, seat)
}

fn can_pay(game: &Game, cx: &PayCostCx) -> bool {
    let Some(amount) = cx.args.first().and_then(|s| s.trim().parse::<i32>().ok()) else {
        return false;
    };
    if amount < 0 {
        return false;
    }
    (0..game.seats())
        .filter(|&p| p != cx.seat && !game.player(p).lost)
        .all(|p| player_can_gain_life(game, p))
}

fn pay(game: &mut Game, _d: &mut dyn Decider, cx: &PayCostCx) -> Option<bool> {
    let Some(amount) = cx.args.first().and_then(|s| s.trim().parse::<i32>().ok()) else {
        return Some(false);
    };
    let others: Vec<Seat> = (1..game.seats())
        .map(|off| (cx.seat + off) % game.seats())
        .filter(|&p| !game.player(p).lost)
        .collect();
    for p in others {
        gain_life(game, p, amount);
    }
    Some(true)
}
