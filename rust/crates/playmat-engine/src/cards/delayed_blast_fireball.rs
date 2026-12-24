//! Delayed Blast Fireball: "Delayed Blast Fireball deals 2 damage to each opponent and each creature they control.
//! If this spell was cast from exile, it deals 5 damage instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("DelayedBlastFireballValue", damage)];

fn damage(game: &Game, _you: Seat, source: ObjId, _x: i32) -> i32 {
    if game.obj(source).cast_from == Some(Zone::Exile) {
        5
    } else {
        2
    }
}
