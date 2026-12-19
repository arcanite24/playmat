//! `AttachedToSourcePredicate`: a permanent attached to the filter's source (Shackles of Treachery: "Whenever this
//! creature deals damage, destroy target Equipment attached to it.").

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate("AttachedToSourcePredicate", attached_to_source)];

/// `input.getObject().isAttachedTo(input.getSourceId())`: true when `id` is attached to `source`.
fn attached_to_source(game: &Game, _you: Seat, source: Option<ObjId>, id: ObjId) -> bool {
    let Some(src) = source else { return false };
    game.attached(id) == Some(src)
}
