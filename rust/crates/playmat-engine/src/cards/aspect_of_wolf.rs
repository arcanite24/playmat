//! Aspect of Wolf splits the Forest count into rounded up and rounded down halves.

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::value("AspectOfWolfValue.UP", rounded_up),
    Handler::value("AspectOfWolfValue.DOWN", rounded_down),
];

fn forests(game: &Game, you: Seat) -> i32 {
    game.battlefield
        .iter()
        .copied()
        .filter(|id| game.obj(*id).controller == you && game.has_subtype(*id, "Forest"))
        .count() as i32
}

fn rounded_up(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    (forests(game, you) + 1) / 2
}

fn rounded_down(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    forests(game, you) / 2
}
