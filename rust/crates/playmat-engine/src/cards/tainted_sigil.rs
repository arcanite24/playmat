//! Tainted Sigil: "{T}, Sacrifice Tainted Sigil: You gain life equal to the total life lost by all players this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("TaintedSigil.AllPlayersLostLifeCount", total_life_lost)];

fn total_life_lost(game: &Game, _you: Seat, _source: ObjId, _x: i32) -> i32 {
    (0..game.seats())
        .filter(|&p| !game.player(p).lost)
        .map(|p| game.player(p).life_lost)
        .sum()
}
