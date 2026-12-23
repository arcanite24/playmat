//! Azure Fleet Admiral: "When Azure Fleet Admiral enters the battlefield, you become the monarch.
//! Azure Fleet Admiral can't be blocked by creatures the monarch controls."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::predicate("AzureFleetAdmiral.AzureFleetAdmiralPredicate", controlled_by_monarch)];

fn controlled_by_monarch(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    game.monarch.is_some_and(|m| game.obj(id).controller == m)
}
