//! `MeatSqueakDynamicValue`: 3 for every seven Foods you control.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("MeatSqueakDynamicValue", calc)];

fn calc(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    let foods = game
        .battlefield
        .iter()
        .filter(|&&id| game.obj(id).controller == you && game.has_subtype(id, "Food"))
        .count() as i32;
    (foods / 7) * 3
}
