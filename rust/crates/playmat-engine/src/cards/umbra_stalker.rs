//! Umbra Stalker: "Chroma -- Umbra Stalker's power and toughness are each equal to the number of black mana symbols
//! in the mana costs of cards in your graveyard."

use super::*;
use crate::card::Color;

pub const HANDLERS: &[Handler] = &[Handler::value(
    "UmbraStalker.ChromaUmbraStalkerCount",
    chroma_black_gy,
)];

fn chroma_black_gy(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    game.player(you)
        .graveyard
        .iter()
        .map(|&id| game.obj(id).def.cost.symbols_of(Color::B) as i32)
        .sum()
}
