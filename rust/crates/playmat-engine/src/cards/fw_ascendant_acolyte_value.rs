//! `AscendantAcolyteValue`: total number of +1/+1 counters on other creatures you control.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("AscendantAcolyteValue", calc)];

fn calc(game: &Game, you: Seat, source: ObjId, _x: i32) -> i32 {
    game.battlefield
        .iter()
        .filter(|&&id| {
            id != source && game.obj(id).controller == you && game.has_type(id, CardType::Creature)
        })
        .map(|&id| game.obj(id).counter("+1/+1"))
        .sum()
}
