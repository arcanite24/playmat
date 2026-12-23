//! Lethargy Trap: "If three or more creatures are attacking, you may pay {U} rather than pay Lethargy Trap's mana
//! cost."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::condition("LethargyTrap.LethargyTrapCondition", three_or_more_attacking)];

fn three_or_more_attacking(game: &Game, _you: Seat, _source: ObjId) -> bool {
    game.battlefield.iter().filter(|&&o| game.obj(o).attacking.is_some()).count() >= 3
}
