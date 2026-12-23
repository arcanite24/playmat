//! `MartialImpetusPredicate`: another attacking creature attacking an opponent of the Aura's controller.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate("MartialImpetusPredicate", pred)];

fn pred(game: &Game, _you: Seat, source: Option<ObjId>, id: ObjId) -> bool {
    let Some(src) = source else {
        return false;
    };
    let aura = game.obj(src);
    let attached = if aura.zone == Zone::Battlefield {
        aura.attached_to
    } else {
        aura.lki_attached_to
    };
    let Some((att, _)) = attached else {
        return false;
    };
    if id == att {
        return false;
    }
    let o = game.obj(id);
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
    defender != aura.controller
}
