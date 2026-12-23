//! `MarchOfTheCanonizedCondition`: your devotion to white and black is seven or greater.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("MarchOfTheCanonizedCondition", check)];

fn check(game: &Game, you: Seat, source: ObjId) -> bool {
    game.value(&Amount::Of(crate::card::Value::Devotion { c: Color::W, c2: Some(Color::B) }), you, source, 0) >= 7
}
