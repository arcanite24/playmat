//! Spectral Deluge: "Return each creature your opponents control with toughness X or less to its owner's hand,
//! where X is the number of Islands you control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate("SpectralDeluge.SpectralDelugePredicate", toughness_le_islands)];

fn toughness_le_islands(game: &Game, you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let islands = game
        .battlefield
        .iter()
        .filter(|&&o| game.obj(o).controller == you && game.has_subtype(o, "Island"))
        .count() as i32;
    game.power_toughness(id).1 <= islands
}
