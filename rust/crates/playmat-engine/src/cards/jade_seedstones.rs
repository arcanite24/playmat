//! Jade Seedstones // Jadeheart Attendant: "When Jadeheart Attendant enters, you gain life equal to the mana value
//! of the exiled card used to craft it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("JadeSeedstones.JadeheartAttendantValue", crafted_mv)];

/// Sums the mana values of the exiled cards linked to this permanent's craft cost.
fn crafted_mv(game: &Game, _you: Seat, source: ObjId, _x: i32) -> i32 {
    let zcc = game
        .resolving_item
        .as_ref()
        .and_then(|item| item.ability.map(|(_, z)| z))
        .unwrap_or_else(|| game.obj(source).zcc);
    game.exile
        .iter()
        .filter(|&&c| game.obj(c).exiled_with == Some((source, zcc)))
        .map(|&c| game.obj(c).def.mana_value() as i32)
        .sum()
}
