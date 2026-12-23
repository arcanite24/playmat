//! `NoiseMarineValue`: number of spells you have cast this turn.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("NoiseMarineValue", calc)];

fn calc(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    game.watch.spells.iter().filter(|s| s.caster == you).count() as i32
}
