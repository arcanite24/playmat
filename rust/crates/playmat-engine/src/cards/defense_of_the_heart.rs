//! Defense of the Heart: `DefenseOfTheHeartCondition` is true when an opponent controls three or more creatures.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition(
    "DefenseOfTheHeart.DefenseOfTheHeartCondition",
    opponent_three_creatures,
)];

fn opponent_three_creatures(game: &Game, you: Seat, _source: ObjId) -> bool {
    (0..game.seats()).any(|seat| {
        seat != you
            && game
                .battlefield
                .iter()
                .filter(|&&id| game.obj(id).controller == seat && game.has_type(id, CardType::Creature))
                .count()
                >= 3
    })
}
