//! Marut: "Trample. When Marut enters, if mana from a Treasure was spent to cast it, create a Treasure token for each
//! mana from a Treasure spent to cast it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("Marut.MarutValue", treasure_mana_spent)];

/// Returns the amount of mana from Treasures spent to cast this permanent.
fn treasure_mana_spent(game: &Game, _you: Seat, source: ObjId, _x: i32) -> i32 {
    game.obj(source).treasure_spent as i32
}
