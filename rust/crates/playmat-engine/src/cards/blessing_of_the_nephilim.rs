//! Blessing of the Nephilim counts the enchanted creature's colors.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("EnchantedCreatureColorsCount", color_count)];

fn color_count(game: &Game, _you: Seat, source: ObjId, _x: i32) -> i32 {
    game.attached(source)
        .map(|creature| game.colors(creature).len() as i32)
        .unwrap_or(0)
}
