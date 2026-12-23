//! `GreatUncleanOneValue`: number of opponents who have less life than you.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("GreatUncleanOneValue", calc)];

fn calc(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    let your_life = game.player(you).life;
    (0..game.seats())
        .filter(|&p| p != you && game.player(p).life < your_life)
        .count() as i32
}
