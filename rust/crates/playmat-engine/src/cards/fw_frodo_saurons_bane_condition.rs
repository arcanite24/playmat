//! `FrodoSauronsBaneCondition`: the Ring has tempted you four or more times this game.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("FrodoSauronsBaneCondition", check)];

fn check(game: &Game, you: Seat, _source: ObjId) -> bool {
    game.player(you).tempted_count >= 4
}
