//! `AttachedToBasicMountainCondition`: the permanent this is attached to is a basic Mountain.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("AttachedToBasicMountainCondition", check)];

fn check(game: &Game, _you: Seat, source: ObjId) -> bool {
    let ench = game.obj(source);
    if ench.zone != Zone::Battlefield {
        return false;
    }
    let Some((att, att_zcc)) = ench.attached_to else {
        return false;
    };
    let land = game.obj(att);
    land.zone == Zone::Battlefield
        && land.zcc == att_zcc
        && game.has_subtype(att, "Mountain")
        && game.has_supertype(att, "BASIC")
}
