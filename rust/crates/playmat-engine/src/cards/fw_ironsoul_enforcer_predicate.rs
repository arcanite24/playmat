//! `IronsoulEnforcerPredicate`: is the source permanent or a commander.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate("IronsoulEnforcerPredicate", pred)];

fn pred(game: &Game, _you: Seat, source: Option<ObjId>, id: ObjId) -> bool {
    source == Some(id) || game.obj(id).is_commander
}
