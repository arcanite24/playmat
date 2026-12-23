//! The Blue Spirit: "You may cast the first creature spell you cast each turn as though it had flash. Whenever a
//! nontoken creature you control enters during combat, draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("TheBlueSpirit.TheBlueSpiritCondition", check)];

fn check(game: &Game, you: Seat, _source: ObjId) -> bool {
    !game.watch.spells.iter().any(|s| s.caster == you && s.creature)
}
