//! `AttachedToControlledPermanentPredicate`: matches permanents attached to a permanent controlled by `you`.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate("AttachedToControlledPermanentPredicate", pred)];

fn pred(game: &Game, you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    game.obj(id).zone == Zone::Battlefield
        && game.attached(id).is_some_and(|perm| game.obj(perm).controller == you)
}
