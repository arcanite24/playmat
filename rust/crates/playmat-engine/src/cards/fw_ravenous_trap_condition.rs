//! `RavenousTrapCondition`: an opponent had three or more cards put into their graveyard from anywhere this turn.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("RavenousTrapCondition", check)];

fn check(game: &Game, you: Seat, _source: ObjId) -> bool {
    (0..game.seats()).filter(|&p| p != you).any(|opp| {
        game.watch
            .to_graveyard
            .iter()
            .filter(|&&(id, _, _)| game.obj(id).owner == opp)
            .count()
            > 2
    })
}
