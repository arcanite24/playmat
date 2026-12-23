//! Tobias, Doomed Conqueror: "When Tobias, Doomed Conqueror dies, create a 2/2 black Zombie creature token for each
//! nontoken creature that died under your control this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value(
    "TobiasDoomedConqueror.TobiasDoomedConquerorValue",
    count,
)];

fn count(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    game.watch.dies.iter().filter(|&&(c, _, is_creature, is_token)| c == you && is_creature && !is_token).count() as i32
}
