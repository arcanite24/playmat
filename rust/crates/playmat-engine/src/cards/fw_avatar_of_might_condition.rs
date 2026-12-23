//! `AvatarOfMightCondition`: an opponent controls at least four more creatures than you.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("AvatarOfMightCondition", check)];

fn check(game: &Game, you: Seat, _source: ObjId) -> bool {
    let yours = game
        .battlefield
        .iter()
        .filter(|&&id| game.obj(id).controller == you && game.has_type(id, CardType::Creature))
        .count();
    (0..game.seats()).filter(|&p| p != you).any(|opp| {
        let theirs = game
            .battlefield
            .iter()
            .filter(|&&id| game.obj(id).controller == opp && game.has_type(id, CardType::Creature))
            .count();
        theirs >= yours + 4
    })
}
