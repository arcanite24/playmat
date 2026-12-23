//! `TheMasterMesmeristPredicate`: permanent has power less than or equal to the source's power (or LKI).

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate("TheMasterMesmeristPredicate", pred)];

fn pred(game: &Game, _you: Seat, source: Option<ObjId>, id: ObjId) -> bool {
    let Some(src) = source else {
        return false;
    };
    let o = game.obj(src);
    let src_power = if o.zone == Zone::Battlefield {
        game.power_toughness(src).0
    } else if let Some(p) = o.power_lki {
        p
    } else {
        o.def.power.unwrap_or(0)
    };
    game.power_toughness(id).0 <= src_power
}
