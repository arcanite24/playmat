//! `AvatarOfWoeCondition`: there are ten or more creature cards in all graveyards.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("AvatarOfWoeCondition", check)];

fn check(game: &Game, _you: Seat, _source: ObjId) -> bool {
    let count: usize = (0..game.seats())
        .map(|p| {
            game.player(p)
                .graveyard
                .iter()
                .filter(|&&id| game.has_type(id, CardType::Creature))
                .count()
        })
        .sum();
    count >= 10
}
