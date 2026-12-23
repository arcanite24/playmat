//! `UndercellarSweepCondition`: you or a player you are attacking has the initiative.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("UndercellarSweepCondition", check)];

fn check(game: &Game, you: Seat, _source: ObjId) -> bool {
    let Some(init) = game.initiative else {
        return false;
    };
    if init == you {
        return true;
    }
    game.battlefield.iter().any(|&id| {
        let o = game.obj(id);
        if o.controller != you {
            return false;
        }
        if o.attacking == Some(init) {
            return true;
        }
        if let Some((pw, pwz)) = o.attacking_pw {
            let pwo = game.obj(pw);
            return pwo.zone == Zone::Battlefield && pwo.zcc == pwz && pwo.controller == init;
        }
        false
    })
}
