//! Seedtime: "Cast this spell only during your turn. Take an extra turn after this one if an opponent cast a blue
//! spell this turn."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::condition("Seedtime.OpponentCastBlueSpellThisTurnCondition", opp_cast_blue)];

fn opp_cast_blue(game: &Game, you: Seat, _source: ObjId) -> bool {
    game.watch.spells.iter().any(|s| s.caster != you && game.colors(s.card).contains(&Color::U))
}
