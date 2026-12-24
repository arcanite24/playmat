//! Lord of Extinction: "Lord of Extinction's power and toughness are each equal to the number of cards in all
//! graveyards."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("LordOfExtinction.LordOfExtinctionDynamicCount", cards_in_graveyards)];

fn cards_in_graveyards(game: &Game, _you: Seat, _source: ObjId, _x: i32) -> i32 {
    (0..game.seats()).map(|s| game.player(s).graveyard.len() as i32).sum()
}
