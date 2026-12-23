//! Threefold Signal: "Each spell you cast that's exactly three colors has replicate {3}."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate(
    "ThreefoldSignal.ThreeColorPredicate",
    is_three_colors,
)];

fn is_three_colors(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    game.colors(id).len() == 3
}
