//! `UrzaTerrainValue.MINE`: returns 2 if the controller controls both an Urza's Tower and an
//! Urza's Power-Plant, otherwise 1.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("UrzaTerrainValue.MINE", urzas_mine_value)];

fn urzas_mine_value(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    let has_tower = game.battlefield.iter().any(|&id| {
        game.obj(id).controller == you
            && game.has_subtype(id, "Urza's")
            && game.has_subtype(id, "Tower")
    });
    let has_power_plant = game.battlefield.iter().any(|&id| {
        game.obj(id).controller == you
            && game.has_subtype(id, "Urza's")
            && game.has_subtype(id, "Power-Plant")
    });
    if has_tower && has_power_plant { 2 } else { 1 }
}
