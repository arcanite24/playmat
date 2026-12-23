//! `NightkinAmbusherCondition`: the defending player for the attacking source has a rad counter.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("NightkinAmbusherCondition", check)];

fn check(game: &Game, _you: Seat, source: ObjId) -> bool {
    let o = game.obj(source);
    if o.zone != Zone::Battlefield {
        return false;
    }
    let defender = if let Some(p) = o.attacking {
        p
    } else if let Some((pw, pwz)) = o.attacking_pw {
        let pwo = game.obj(pw);
        if pwo.zone == Zone::Battlefield && pwo.zcc == pwz {
            pwo.controller
        } else {
            return false;
        }
    } else {
        return false;
    };
    game.player(defender).counters.iter().filter(|(n, _)| n == "rad").map(|(_, k)| *k).sum::<i32>() >= 1
}
