//! `GloriousEnforcerCondition`: you have more life than an opponent.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("GloriousEnforcerCondition", check)];

fn check(game: &Game, you: Seat, _source: ObjId) -> bool {
    let your_life = game.player(you).life;
    (0..game.seats()).filter(|&p| p != you).any(|opp| your_life > game.player(opp).life)
}
