//! Cavern-Hoard Dragon's value is the greatest number of artifacts an opponent controls.

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::value("CavernHoardDragon.CavernHoardDragonCount", greatest_opponent_artifacts)];

fn greatest_opponent_artifacts(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    (0..game.seats())
        .filter(|&player| player != you && !game.player(player).lost)
        .map(|player| {
            game.battlefield
                .iter()
                .filter(|&&id| game.obj(id).controller == player && game.has_type(id, CardType::Artifact))
                .count() as i32
        })
        .max()
        .unwrap_or(0)
}
