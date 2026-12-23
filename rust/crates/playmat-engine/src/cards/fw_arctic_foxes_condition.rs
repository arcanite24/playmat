//! `ArcticFoxesCondition`: the defending player for the attacking source controls a snow land.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("ArcticFoxesCondition", check)];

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
    game.battlefield.iter().any(|&id| {
        game.obj(id).controller == defender
            && game.has_type(id, CardType::Land)
            && game.has_supertype(id, "SNOW")
    })
}
