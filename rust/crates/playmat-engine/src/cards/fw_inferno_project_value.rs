//! `InfernoProjectValue`: total mana value of instant and sorcery cards in your graveyard.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("InfernoProjectValue", calc)];

fn calc(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    game.player(you)
        .graveyard
        .iter()
        .filter(|&&id| game.has_type(id, CardType::Instant) || game.has_type(id, CardType::Sorcery))
        .map(|&id| game.obj(id).def.mana_value() as i32)
        .sum()
}
