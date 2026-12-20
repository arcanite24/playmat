//! Shared Animosity: "Whenever a creature you control attacks, it gets +1/+0 until end of turn for each other
//! attacking creature that shares a creature type with it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SharedAnimosity.SharedAnimosityEffect", apply)];

fn shares_creature_type(game: &Game, a: ObjId, b: ObjId) -> bool {
    let a_obj = game.obj(a);
    let b_obj = game.obj(b);
    if a_obj.def.all_creature_types {
        return b_obj.def.all_creature_types
            || b_obj.def.subtypes.iter().any(|s| !crate::card::NON_CREATURE_TYPES.contains(&s.as_str()))
            || b_obj.creature_types.as_ref().is_some_and(|ts| !ts.is_empty());
    }
    if b_obj.def.all_creature_types {
        return a_obj.def.subtypes.iter().any(|s| !crate::card::NON_CREATURE_TYPES.contains(&s.as_str()))
            || a_obj.creature_types.as_ref().is_some_and(|ts| !ts.is_empty());
    }
    if let Some(types) = a_obj.creature_types.as_ref() {
        return types.iter().any(|s| !crate::card::NON_CREATURE_TYPES.contains(&s.as_str()) && game.has_subtype(b, s));
    }
    if game
        .added_subtypes(a)
        .iter()
        .any(|s| !crate::card::NON_CREATURE_TYPES.contains(s) && game.has_subtype(b, s))
    {
        return true;
    }
    a_obj
        .def
        .subtypes
        .iter()
        .any(|s| !crate::card::NON_CREATURE_TYPES.contains(&s.as_str()) && game.has_subtype(b, s))
}

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(attacker) = cx.obj(0) else { return Some(()) };
    if game.obj(attacker).zone != Zone::Battlefield {
        return Some(());
    }
    let count = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            id != attacker
                && game.has_type(id, CardType::Creature)
                && game.obj(id).attacking.is_some()
                && shares_creature_type(game, attacker, id)
        })
        .count() as i32;
    if count > 0 {
        boost(game, attacker, count, 0, Duration::EndOfTurn);
    }
    Some(())
}
