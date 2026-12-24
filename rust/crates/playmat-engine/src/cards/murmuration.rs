//! Murmuration: "Birds you control get +1/+1 and have vigilance. At the beginning of your end step, for each spell
//! you've cast this turn, create a 1/2 blue Bird creature token with flying named Storm Crow."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value(
    "Murmuration.MurmurationDynamicValue",
    spells_cast_this_turn,
)];

/// Counts how many spells `you` have cast this turn.
fn spells_cast_this_turn(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    game.watch.spells.iter().filter(|s| s.caster == you).count() as i32
}
