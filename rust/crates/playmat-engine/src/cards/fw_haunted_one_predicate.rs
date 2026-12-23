//! `HauntedOnePredicate`: permanent shares a creature type with the source permanent (or its LKI).

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate("HauntedOnePredicate", pred)];

fn has_any_creature_type_def(def: &crate::card::CardDef) -> bool {
    def.all_creature_types
        || def
            .subtypes
            .iter()
            .any(|s| !crate::card::NON_CREATURE_TYPES.contains(&s.as_str()))
}

fn pred(game: &Game, _you: Seat, source: Option<ObjId>, id: ObjId) -> bool {
    let Some(src) = source else {
        return false;
    };
    let so = game.obj(src);
    let src_def = if so.zone == Zone::Battlefield {
        &so.def
    } else if let Some(lki) = &so.lki_def {
        lki
    } else {
        &so.def
    };
    let io = game.obj(id);
    if src_def.all_creature_types && has_any_creature_type_def(&io.def) {
        return true;
    }
    if io.def.all_creature_types && has_any_creature_type_def(src_def) {
        return true;
    }
    src_def.subtypes.iter().any(|s| {
        !crate::card::NON_CREATURE_TYPES.contains(&s.as_str()) && game.has_subtype(id, s)
    })
}
