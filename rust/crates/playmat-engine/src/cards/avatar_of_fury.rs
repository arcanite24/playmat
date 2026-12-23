//! Avatar of Fury: `AvatarOfFuryCondition` is true when an opponent controls seven or more lands.

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::condition("AvatarOfFury.AvatarOfFuryCondition", opponent_seven_lands)];

fn opponent_seven_lands(game: &Game, you: Seat, _source: ObjId) -> bool {
    (0..game.seats()).any(|seat| {
        seat != you
            && game
                .battlefield
                .iter()
                .filter(|&&id| game.obj(id).controller == seat && game.has_type(id, CardType::Land))
                .count()
                >= 7
    })
}
