//! Endemic Plague: "As an additional cost to cast this spell, sacrifice a creature. Destroy all creatures that share a
//! creature type with the sacrificed creature. They can't be regenerated."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("EndemicPlague.EndemicPlagueEffect", apply)];

/// Returns whether `id` shares a creature type with `sac`, using last known information for `sac`.
fn shares_creature_type(game: &Game, sac: ObjId, id: ObjId) -> bool {
    let sac_obj = game.obj(sac);
    let sac_def = if sac_obj.zone == Zone::Battlefield {
        &sac_obj.def
    } else {
        sac_obj.lki_def.as_ref().unwrap_or(&sac_obj.def)
    };
    let id_obj = game.obj(id);
    if sac_def.all_creature_types {
        return id_obj.def.all_creature_types
            || id_obj.def.subtypes.iter().any(|s| !crate::card::NON_CREATURE_TYPES.contains(&s.as_str()))
            || (id_obj.zone == Zone::Battlefield && id_obj.creature_types.as_ref().is_some_and(|ts| !ts.is_empty()));
    }
    if id_obj.def.all_creature_types {
        return sac_def.subtypes.iter().any(|s| !crate::card::NON_CREATURE_TYPES.contains(&s.as_str()))
            || (sac_obj.zone == Zone::Battlefield && sac_obj.creature_types.as_ref().is_some_and(|ts| !ts.is_empty()));
    }
    if sac_obj.zone == Zone::Battlefield {
        if let Some(types) = sac_obj.creature_types.as_ref() {
            return types
                .iter()
                .any(|s| !crate::card::NON_CREATURE_TYPES.contains(&s.as_str()) && game.has_subtype(id, s));
        }
        if game
            .added_subtypes(sac)
            .iter()
            .any(|s| !crate::card::NON_CREATURE_TYPES.contains(s) && game.has_subtype(id, s))
        {
            return true;
        }
    }
    sac_def
        .subtypes
        .iter()
        .any(|s| !crate::card::NON_CREATURE_TYPES.contains(&s.as_str()) && game.has_subtype(id, s))
}

/// Destroys (without regeneration) every active creature sharing a creature type with the creature sacrificed to cast
/// this spell.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(&sac) = cx.item.sacrificed.first() else {
        return Some(());
    };
    let to_destroy: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| {
            !game.obj(o).phased_out && game.has_type(o, CardType::Creature) && shares_creature_type(game, sac, o)
        })
        .collect();
    for o in to_destroy {
        destroy_with(game, o, false);
    }
    Some(())
}
