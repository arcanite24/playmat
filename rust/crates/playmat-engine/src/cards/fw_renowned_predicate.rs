//! `RenownedPredicate`: matches permanents that are renowned.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate("RenownedPredicate", pred)];

fn pred(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    game.obj(id).zone == Zone::Battlefield && game.obj(id).marks.iter().any(|m| m == "renowned")
}
