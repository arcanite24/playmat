//! Chameleon Spirit's value is the number of permanents of its chosen color opponents control.

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::value("ChameleonSpirit.PermanentsOfTheChosenColorOpponentsControlCount", permanents_of_chosen_color)];

fn permanents_of_chosen_color(game: &Game, you: Seat, source: ObjId, _x: i32) -> i32 {
    let Some(color) = super::hall_of_triumph::chosen_color(game, source) else { return 0 };
    game.battlefield
        .iter()
        .filter(|&&id| {
            let permanent = game.obj(id);
            permanent.controller != you && !game.player(permanent.controller).lost && game.colors(id).contains(&color)
        })
        .count() as i32
}
