//! Endless Ranks of the Dead: "At the beginning of your upkeep, create X 2/2 black Zombie creature tokens, where X
//! is half the number of Zombies you control, rounded down."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("EndlessRanksOfTheDead.HalfZombiesCount", half_zombies)];

fn half_zombies(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    game.battlefield.iter().filter(|id| game.obj(**id).controller == you && game.has_subtype(**id, "Zombie")).count()
        as i32
        / 2
}
