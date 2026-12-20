//! `UrzaTerrainValue.TOWER`: 3 if you control an Urza's Mine and an Urza's Power-Plant, otherwise 1.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("UrzaTerrainValue.TOWER", urza_tower_value)];

fn urza_tower_value(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    let has_urzas = |sub: &str| {
        game.battlefield
            .iter()
            .any(|&id| game.obj(id).controller == you && game.has_subtype(id, "Urza's") && game.has_subtype(id, sub))
    };
    if has_urzas("Mine") && has_urzas("Power-Plant") { 3 } else { 1 }
}
