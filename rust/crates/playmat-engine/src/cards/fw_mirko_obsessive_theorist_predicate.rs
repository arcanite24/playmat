//! `MirkoObsessiveTheoristPredicate`: card has power less than the source permanent's power (or LKI).

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate("MirkoObsessiveTheoristPredicate", pred)];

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
        so.def.power.unwrap_or(0)
    };
    let obj_power = if game.obj(id).zone == Zone::Battlefield {
        game.power_toughness(id).0
    } else {
        game.obj(id).def.power.unwrap_or(0)
    };
    obj_power < src_power
}
