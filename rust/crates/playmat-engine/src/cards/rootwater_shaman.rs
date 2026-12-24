//! Rootwater Shaman: "You may cast Aura spells with enchant creature as though they had flash."

use super::*;
use crate::card::{Pred, TargetDef};

pub const HANDLERS: &[Handler] =
    &[Handler::predicate("RootwaterShaman.RootwaterShamanAbilityPredicate", enchant_creature_aura)];

/// Matches objects that have an Enchant ability targeting a creature (`Enchant creature`).
fn enchant_creature_aura(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let def = &game.obj(id).def;
    if !def.abilities.iter().any(|a| matches!(a, AbilityDef::EnchantAbility)) {
        return false;
    }
    matches!(
        def.spell.targets.first(),
        Some(TargetDef::TargetPermanent { filter, .. })
            if filter.0.len() == 1 && matches!(filter.0[0], Pred::Type { t: CardType::Creature })
    )
}
