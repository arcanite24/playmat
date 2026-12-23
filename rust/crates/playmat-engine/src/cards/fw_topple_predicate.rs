//! `TopplePredicate`: permanent has power greater than or equal to the greatest power among all creatures.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate("TopplePredicate", pred)];

fn pred(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let max_power = game
        .battlefield
        .iter()
        .filter(|&&oid| game.has_type(oid, CardType::Creature))
        .map(|&oid| game.power_toughness(oid).0)
        .max()
        .unwrap_or(0);
    game.power_toughness(id).0 >= max_power
}
