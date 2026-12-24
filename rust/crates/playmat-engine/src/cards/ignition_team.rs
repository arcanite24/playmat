//! Ignition Team: "Ignition Team enters the battlefield with X +1/+1 counters on it, where X is the number of tapped
//! lands on the battlefield."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::value("IgnitionTeam.TappedLandsCount", tapped_lands)];

fn tapped_lands(game: &Game, _you: Seat, _source: ObjId, _x: i32) -> i32 {
    game.battlefield
        .iter()
        .filter(|&&id| game.obj(id).tapped && game.has_type(id, CardType::Land))
        .count() as i32
}
