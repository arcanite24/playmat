//! `PermanentsYouOwnThatOpponentsControlCount`: the number of active permanents you own that an
//! opponent controls (Zedruu the Greathearted).

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("PermanentsYouOwnThatOpponentsControlCount", calc)];

fn calc(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    let opponents = game.opponents_of(you);
    game.battlefield
        .iter()
        .filter(|&&id| {
            let o = game.obj(id);
            !o.phased_out && o.owner == you && o.controller != o.owner && opponents.contains(&o.controller)
        })
        .count() as i32
}
