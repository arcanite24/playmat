//! Soulless One: "Soulless One's power and toughness are each equal to the number of Zombies on the battlefield plus
//! the number of Zombie cards in all graveyards."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("SoullessOne.SoullessOneDynamicCount", count_zombies)];

fn count_zombies(game: &Game, _you: Seat, _source: ObjId, _x: i32) -> i32 {
    let bf = game.battlefield.iter().filter(|&&o| game.has_subtype(o, "Zombie")).count();
    let gy: usize = (0..game.seats())
        .filter(|&p| !game.player(p).lost)
        .flat_map(|p| game.player(p).graveyard.iter())
        .filter(|&&c| game.obj(c).def.subtypes.iter().any(|s| s == "Zombie"))
        .count();
    (bf + gy) as i32
}
