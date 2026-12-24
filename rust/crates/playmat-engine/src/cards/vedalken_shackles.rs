//! Vedalken Shackles: "You may choose not to untap Vedalken Shackles during your untap step. {2}, {T}: Gain control
//! of target creature with power less than or equal to the number of Islands you control for as long as Vedalken
//! Shackles remains tapped."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::predicate("VedalkenShackles.PowerIslandPredicate", power_le_islands)];

/// Matches creatures whose power is at most the number of Islands controlled by `you`.
fn power_le_islands(game: &Game, you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let islands = game
        .battlefield
        .iter()
        .filter(|&&o| game.obj(o).controller == you && game.has_subtype(o, "Island"))
        .count() as i32;
    game.power_toughness(id).0 <= islands
}
