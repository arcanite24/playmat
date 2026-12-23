//! `BilboBirthdayCelebrantCondition`: you have 111 or more life.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("BilboBirthdayCelebrantCondition", check)];

fn check(game: &Game, you: Seat, _source: ObjId) -> bool {
    game.player(you).life >= 111
}
