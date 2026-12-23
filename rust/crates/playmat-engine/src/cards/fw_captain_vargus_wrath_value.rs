//! `CaptainVargusWrathValue`: number of times you have cast a commander this game.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("CaptainVargusWrathValue", calc)];

fn calc(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    game.player(you).commander_casts.iter().map(|(_, n)| *n).sum::<u32>() as i32
}
