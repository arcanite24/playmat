//! Moonshae Pixie: "When Moonshae Pixie enters the battlefield, draw cards equal to the number of opponents who were
//! dealt combat damage this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("MoonshaePixie.MoonshaePixieValue", count)];

fn count(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    (0..game.seats())
        .filter(|&opp| opp != you && game.combat_damaged_players.iter().any(|&(_, p)| p == opp))
        .count() as i32
}
