//! Rose Tyler: "Rose Tyler gets +1/+1 for each time counter on it. Bad Wolf -- Whenever Rose Tyler attacks, put a time
//! counter on it for each suspended card you own and each other permanent you control with a time counter on it.
//! Doctor's companion"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("RoseTyler.RoseTylerValue", time_count)];

/// Counts suspended cards you own in exile plus other permanents you control with time counters on them.
fn time_count(game: &Game, you: Seat, source: ObjId, _x: i32) -> i32 {
    let permanents = game
        .battlefield
        .iter()
        .filter(|&&id| id != source && game.obj(id).controller == you && game.obj(id).counter("time") > 0)
        .count();
    let suspended = game
        .exile
        .iter()
        .filter(|&&id| {
            let o = game.obj(id);
            o.owner == you && o.suspended
        })
        .count();
    (permanents + suspended) as i32
}
