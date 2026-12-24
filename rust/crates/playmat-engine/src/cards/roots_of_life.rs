//! Roots of Life: "As Roots of Life enters, choose Island or Swamp. Whenever a land of the chosen type an opponent
//! controls becomes tapped, you gain 1 life."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate("RootsOfLife.RootsOfLifePredicate", matches_chosen_type)];

/// Matches lands that have the subtype chosen as Roots of Life entered (`ModeChoice.ISLAND` or `ModeChoice.SWAMP`).
fn matches_chosen_type(game: &Game, _you: Seat, source: Option<ObjId>, id: ObjId) -> bool {
    let Some(src) = source else { return false };
    let marks = &game.obj(src).marks;
    if marks.iter().any(|m| m == "mode:Island") {
        game.has_subtype(id, "Island")
    } else if marks.iter().any(|m| m == "mode:Swamp") {
        game.has_subtype(id, "Swamp")
    } else {
        false
    }
}
