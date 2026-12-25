//! Talara's Battalion: "Trample. Cast this spell only if you've cast another green spell this turn."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::condition("TalarasBattalion.TalarasBattalionWatcher.checkSpell", check).in_any_zone()];

fn check(game: &Game, you: Seat, _source: ObjId) -> bool {
    game.watch.spells.iter().any(|s| s.caster == you && game.colors(s.card).contains(&Color::G))
}
