//! `CurseOfSurveillanceValue`: number of Curses attached to the active player.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("CurseOfSurveillanceValue", calc)];

fn calc(game: &Game, _you: Seat, _source: ObjId, _x: i32) -> i32 {
    let Some(active) = game.active else {
        return 0;
    };
    game.battlefield
        .iter()
        .filter(|&&id| {
            game.obj(id).attached_to_player == Some(active) && game.has_subtype(id, "Curse")
        })
        .count() as i32
}
