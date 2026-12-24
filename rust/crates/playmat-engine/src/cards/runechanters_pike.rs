//! Runechanter's Pike: "Equipped creature has first strike and gets +X/+0 where X is the number of instant and
//! sorcery cards in your graveyard. Equip {2}"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("RunechantersPike.RunechantersPikeValue", gy_instants_sorceries)];

/// Counts instant and sorcery cards in your graveyard.
fn gy_instants_sorceries(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    game.player(you)
        .graveyard
        .iter()
        .filter(|&&c| game.has_type(c, CardType::Instant) || game.has_type(c, CardType::Sorcery))
        .count() as i32
}
