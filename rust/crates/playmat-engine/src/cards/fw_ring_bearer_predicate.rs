//! `RingBearerPredicate`: matches a permanent that is its controller's Ring-bearer.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate("RingBearerPredicate", is_ring_bearer)];

fn is_ring_bearer(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    game.obj(id).zone == Zone::Battlefield && game.obj(id).ring_bearer
}
