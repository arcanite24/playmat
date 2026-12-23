//! Timber Protector: "Other Treefolk creatures you control get +1/+1. Other Treefolk and Forests you control have
//! indestructible."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate(
    "TimberProtector.TimberProtectorPredicate",
    matches,
)];

fn matches(game: &Game, _you: Seat, source: Option<ObjId>, id: ObjId) -> bool {
    if source == Some(id) {
        game.has_subtype(id, "Forest")
    } else {
        game.has_subtype(id, "Forest") || game.has_subtype(id, "Treefolk")
    }
}
