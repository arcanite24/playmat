//! Storm Entity: "Haste. Storm Entity enters with a +1/+1 counter on it for each other spell cast this turn."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::value("StormEntity.OtherSpellsCastThisTurnCount", other_spells_cast)];

fn other_spells_cast(game: &Game, _you: Seat, _source: ObjId, _x: i32) -> i32 {
    (game.watch.spells.len() as i32 - 1).max(0)
}
