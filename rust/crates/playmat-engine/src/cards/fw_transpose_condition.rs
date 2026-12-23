//! `TransposeCondition`: this spell was cast from your hand.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("TransposeCondition", check)];

fn check(game: &Game, _you: Seat, source: ObjId) -> bool {
    game.obj(source).cast_from == Some(Zone::Hand)
}
