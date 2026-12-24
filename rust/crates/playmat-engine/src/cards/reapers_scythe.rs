//! Reaper's Scythe: "Job select. At the beginning of your end step, put a soul counter on this Equipment for each
//! player who lost life this turn. Equipped creature gets +1/+1 for each soul counter on this Equipment and is an
//! Assassin in addition to its other types. Equip {2}"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("ReapersScythe.ReapersScytheValue", players_lost_life)];

/// Counts players still in the game who lost life this turn.
fn players_lost_life(game: &Game, _you: Seat, _source: ObjId, _x: i32) -> i32 {
    (0..game.seats())
        .filter(|&p| !game.player(p).lost && game.player(p).life_lost > 0)
        .count() as i32
}
