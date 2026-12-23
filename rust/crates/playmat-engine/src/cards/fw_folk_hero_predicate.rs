//! `FolkHeroPredicate`: spell shares a creature type with the source permanent while it is on the battlefield.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate("FolkHeroPredicate", pred)];

fn has_any_creature_type(game: &Game, id: ObjId) -> bool {
    let o = game.obj(id);
    o.def.all_creature_types
        || o.def
            .subtypes
            .iter()
            .any(|s| !crate::card::NON_CREATURE_TYPES.contains(&s.as_str()))
}

fn pred(game: &Game, _you: Seat, source: Option<ObjId>, id: ObjId) -> bool {
    let Some(src) = source else {
        return false;
    };
    let so = game.obj(src);
    if so.zone != Zone::Battlefield {
        return false;
    }
    let io = game.obj(id);
    if so.def.all_creature_types && has_any_creature_type(game, id) {
        return true;
    }
    if io.def.all_creature_types && has_any_creature_type(game, src) {
        return true;
    }
    io.def.subtypes.iter().any(|s| {
        !crate::card::NON_CREATURE_TYPES.contains(&s.as_str()) && game.has_subtype(src, s)
    })
}
