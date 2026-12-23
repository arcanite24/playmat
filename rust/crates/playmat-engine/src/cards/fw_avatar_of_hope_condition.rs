//! `AvatarOfHopeCondition`: you have 3 or less life.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("AvatarOfHopeCondition", check)];

fn check(game: &Game, you: Seat, _source: ObjId) -> bool {
    game.player(you).life <= 3
}
