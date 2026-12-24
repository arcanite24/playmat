//! Gnoll War Band: "This spell costs {1} less to cast for each opponent who was dealt damage this turn."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::value("GnollWarBand.GnollWarBandValue", opponents_dealt_damage)];

fn opponents_dealt_damage(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    (0..game.seats())
        .filter(|&opp| opp != you && game.damaged_players.iter().any(|(_, _, p)| *p == opp))
        .count() as i32
}
