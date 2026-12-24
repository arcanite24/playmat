//! Culling Scales: "At the beginning of your upkeep, destroy target nonland permanent with the lowest mana value."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::predicate("CullingScales.HasLowestCMCAmongstNonlandPermanentsPredicate", lowest_nonland_mana_value)];

fn lowest_nonland_mana_value(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let mana_value = game.obj(id).def.mana_value();
    !game.battlefield.iter().any(|other| {
        let other = game.obj(*other);
        other.zone == Zone::Battlefield
            && !other.phased_out
            && !game.has_type(other.id, CardType::Land)
            && other.def.mana_value() < mana_value
    })
}
