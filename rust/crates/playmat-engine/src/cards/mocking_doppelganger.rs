//! Mocking Doppelganger: "Flash. You may have Mocking Doppelganger enter as a copy of a creature an opponent
//! controls, except it has 'Other creatures with the same name as this creature are goaded.'"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate(
    "MockingDoppelganger.MockingDoppelgangerPredicate",
    same_name_as_source,
)];

/// True when `id` has the same non-empty name as the source permanent while it is on the battlefield.
fn same_name_as_source(game: &Game, _you: Seat, source: Option<ObjId>, id: ObjId) -> bool {
    let Some(src) = source else {
        return false;
    };
    if game.obj(src).zone != Zone::Battlefield {
        return false;
    }
    let src_name = game.obj(src).name();
    !src_name.is_empty() && game.obj(id).name() == src_name
}
