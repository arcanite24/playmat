//! `TransformablePredicate`: matches permanents that can transform (have a transforming back face, or are currently
//! showing the back face of a transforming double-faced card).

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate("TransformablePredicate", is_transformable)];

fn is_transformable(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let o = game.obj(id);
    o.zone == Zone::Battlefield
        && (o.def.transform_back.is_some()
            || o.front.as_ref().is_some_and(|f| f.transform_back.is_some()))
}
