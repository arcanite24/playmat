//! `BaelothBarritylEntertainerPredicate`: permanent has power less than the source's power (or LKI).

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate("BaelothBarritylEntertainerPredicate", pred)];

fn pred(game: &Game, _you: Seat, source: Option<ObjId>, id: ObjId) -> bool {
    let Some(src) = source else {
        return false;
    };
    let so = game.obj(src);
    let src_power = if so.zone == Zone::Battlefield {
        game.power_toughness(src).0
    } else if let Some(p) = so.power_lki {
        p
    } else {
        so.def.power
    };
    game.power_toughness(id).0 < src_power
}
