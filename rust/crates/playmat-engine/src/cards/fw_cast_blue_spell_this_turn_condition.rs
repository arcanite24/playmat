//! `CastBlueSpellThisTurnCondition`: you cast another blue spell this turn.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("CastBlueSpellThisTurnCondition", check)];

fn check(game: &Game, you: Seat, source: ObjId) -> bool {
    game.watch.spells.iter().any(|s| {
        s.caster == you && s.card != source && game.colors(s.card).contains(&Color::U)
    })
}
