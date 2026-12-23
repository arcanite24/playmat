//! `TelimTorsEdictPredicate`: permanent is controlled or owned by you.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate("TelimTorsEdictPredicate", pred)];

fn pred(game: &Game, you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let o = game.obj(id);
    o.controller == you || o.owner == you
}
