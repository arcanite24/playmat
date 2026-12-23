//! Ezio, Brash Novice: "As long as Ezio has two or more counters on it, it has first strike and is an Assassin in
//! addition to its other types."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("EzioBrashNovice.EzioBrashNoviceCondition", holds)];

fn holds(game: &Game, _you: Seat, source: ObjId) -> bool {
    game.obj(source).zone == Zone::Battlefield
        && game.obj(source).counters.iter().map(|(_, n)| (*n).max(0)).sum::<i32>() >= 2
}
