//! Devout Harpist: "{T}: Destroy target artifact or enchantment attached to a creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate("DevoutHarpist.DevoutHarpistPredicate", attached_to_creature)];

fn attached_to_creature(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    game.attached(id).is_some_and(|attached| game.has_type(attached, CardType::Creature))
}
