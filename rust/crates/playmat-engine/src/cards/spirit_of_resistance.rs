//! Spirit of Resistance: `SpiritOfResistanceCondition` is true when you control a permanent of each color.

use super::*;
use crate::card::Color;

pub const HANDLERS: &[Handler] = &[Handler::condition(
    "SpiritOfResistance.SpiritOfResistanceCondition",
    all_five_colors,
)];

fn all_five_colors(game: &Game, you: Seat, _source: ObjId) -> bool {
    let mut seen = [false; 5];
    for &id in game.battlefield.iter() {
        if game.obj(id).controller != you {
            continue;
        }
        for c in game.colors(id) {
            if let Some(idx) = Color::ALL.iter().position(|x| *x == c) {
                seen[idx] = true;
            }
        }
        if seen.iter().all(|&b| b) {
            return true;
        }
    }
    false
}
