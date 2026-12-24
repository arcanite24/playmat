//! Fungal Behemoth's power and toughness equal the +1/+1 counters on creatures you control.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("P1P1CountersOnControlledCreaturesCount", count_counters)];

fn count_counters(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    game.battlefield
        .iter()
        .filter(|&&id| game.obj(id).controller == you && game.has_type(id, CardType::Creature))
        .map(|&&id| game.obj(id).counter("+1/+1"))
        .sum()
}
