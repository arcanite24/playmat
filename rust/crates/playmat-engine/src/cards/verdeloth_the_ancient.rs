//! Verdeloth the Ancient: "Kicker {X}. Saproling creatures and other Treefolk creatures get +1/+1. When Verdeloth
//! the Ancient enters the battlefield, if it was kicked, create X 1/1 green Saproling creature tokens."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate("VerdelothTheAncient.VerdelothTheAncientPredicate", pred)];

fn pred(game: &Game, _you: Seat, src: Option<ObjId>, id: ObjId) -> bool {
    if Some(id) == src {
        game.has_subtype(id, "Saproling")
    } else {
        game.has_subtype(id, "Treefolk") || game.has_subtype(id, "Saproling")
    }
}
