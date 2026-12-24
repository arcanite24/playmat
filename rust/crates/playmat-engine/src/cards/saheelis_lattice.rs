//! Saheeli's Lattice // Mastercraft Raptor: "Mastercraft Raptor's power is equal to the total power of the exiled
//! cards used to craft it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("SaheelisLattice.MastercraftRaptorValue", crafted_power)];

/// Sums the power of all cards in exile that were exiled to craft this permanent.
fn crafted_power(game: &Game, _you: Seat, source: ObjId, _x: i32) -> i32 {
    let zcc = game.obj(source).zcc;
    game.exile
        .iter()
        .filter(|&&c| game.obj(c).exiled_with == Some((source, zcc)))
        .map(|&c| game.obj(c).def.power)
        .sum()
}
