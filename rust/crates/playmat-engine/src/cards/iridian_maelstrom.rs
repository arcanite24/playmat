//! Iridian Maelstrom: "Destroy each creature that isn't all colors."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::predicate("IridianMaelstrom.IridianMaelstromPredicate", not_all_colors)];

fn not_all_colors(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    game.colors(id).len() < 5
}
