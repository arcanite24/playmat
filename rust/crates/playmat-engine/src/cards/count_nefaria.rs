//! `CountNefariaCondition`: you have sacrificed a permanent this turn.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("CountNefariaCondition", check)];

fn check(game: &Game, you: Seat, _source: ObjId) -> bool {
    game.watch.sacrificed.iter().any(|&(p, _)| p == you)
}
