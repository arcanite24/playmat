//! Laquatus's Disdain: "Counter target spell cast from a graveyard. Draw a card."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::predicate("LaquatussDisdain.LaquatussDisdainPredicate", cast_from_graveyard)];

fn cast_from_graveyard(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let o = game.obj(id);
    o.zone == Zone::Stack && o.cast_from == Some(Zone::Graveyard)
}
