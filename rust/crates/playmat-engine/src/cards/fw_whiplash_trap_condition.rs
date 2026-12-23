//! `WhiplashTrapCondition`: an opponent had two or more creatures enter the battlefield under their control this turn.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("WhiplashTrapCondition", check)];

fn check(game: &Game, you: Seat, _source: ObjId) -> bool {
    (0..game.seats()).filter(|&p| p != you).any(|opp| {
        game.watch
            .entered
            .iter()
            .filter(|&&(p, _, is_creature, _)| p == opp && is_creature)
            .count()
            >= 2
    })
}
