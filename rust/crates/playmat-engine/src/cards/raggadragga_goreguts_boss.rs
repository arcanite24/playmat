//! `RaggadraggaGoregutsBossCreaturePredicate`: permanent has a mana ability.

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::predicate("RaggadraggaGoregutsBossCreaturePredicate", pred)];

fn pred(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let o = game.obj(id);
    if o.def.abilities.iter().any(|a| {
        a.mana().is_some()
            || matches!(
                a,
                AbilityDef::CardManaAbility { .. }
                    | AbilityDef::ChosenColorManaAbility { .. }
                    | AbilityDef::TapForManaAllTriggeredManaAbility { .. }
                    | AbilityDef::EnchantedTappedTriggeredManaAbility { .. }
            )
    }) {
        return true;
    }
    game.granted_abilities(id).iter().any(|a| {
        a.mana().is_some()
            || matches!(
                a,
                AbilityDef::CardManaAbility { .. }
                    | AbilityDef::ChosenColorManaAbility { .. }
                    | AbilityDef::TapForManaAllTriggeredManaAbility { .. }
                    | AbilityDef::EnchantedTappedTriggeredManaAbility { .. }
            )
    })
}
