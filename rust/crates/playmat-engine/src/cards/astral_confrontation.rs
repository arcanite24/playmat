//! Astral Confrontation counts the opponents its controller attacked this combat.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("AstralConfrontation.AstralConfrontationValue", attacked_opponents)];

fn attacked_opponents(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    let mut defenders: Vec<Seat> = game
        .watch
        .attacked_players_combat
        .iter()
        .filter_map(|&(attacker, defender)| (attacker == you).then_some(defender))
        .collect();
    defenders.sort_unstable();
    defenders.dedup();
    defenders.len() as i32
}
