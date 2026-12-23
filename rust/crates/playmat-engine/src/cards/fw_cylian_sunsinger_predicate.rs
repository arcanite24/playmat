//! `CylianSunsingerPredicate`: same object as source, or shares a name with source (or its LKI).

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate("CylianSunsingerPredicate", pred)];

fn pred(game: &Game, _you: Seat, source: Option<ObjId>, id: ObjId) -> bool {
    let Some(src) = source else {
        return false;
    };
    if id == src {
        return true;
    }
    let src_name = &game.obj(src).def.name;
    !src_name.is_empty() && game.obj(id).def.name == *src_name
}
