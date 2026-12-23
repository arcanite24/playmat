//! `ChronatogTotemCondition`: the source permanent is on the battlefield and is a creature.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("ChronatogTotemCondition", check)];

fn check(game: &Game, _you: Seat, source: ObjId) -> bool {
    game.obj(source).zone == Zone::Battlefield && game.has_type(source, CardType::Creature)
}
