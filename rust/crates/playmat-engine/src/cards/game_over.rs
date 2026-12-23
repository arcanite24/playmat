//! Game Over: "This spell costs {2} less to cast if a player's life total is less than or equal to half their starting
//! life total. Destroy all creatures."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("GameOver.GameOverCondition", half_life)];

fn half_life(game: &Game, _you: Seat, _source: ObjId) -> bool {
    let starting = game.starting_life;
    (0..game.seats()).any(|p| !game.player(p).lost && 2 * game.player(p).life <= starting)
}
