//! Firkraag, Cunning Instigator: identify creatures that were required to attack this combat.

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::predicate("FirkraagCunningInstigator.FirkraagCunningInstigatorPredicate", was_required_to_attack)];

fn was_required_to_attack(game: &Game, _: Seat, _: Option<ObjId>, id: ObjId) -> bool {
    game.must_attack(id)
}
