//! Titan of Littjara: "As Titan of Littjara enters, choose a creature type. Titan of Littjara is the chosen type in
//! addition to its other types. Whenever Titan of Littjara enters or attacks, you may draw a card for each other
//! creature you control that shares a creature type with it. If you do, discard a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TitanOfLittjara.TitanOfLittjaraEffect", apply)];

/// Whether `other` on the battlefield shares a creature type with `titan` (permanent or LKI battlefield).
fn shares_creature_type(game: &Game, titan: ObjId, titan_zcc: u32, other: ObjId) -> bool {
    let t_obj = game.obj(titan);
    let o_obj = game.obj(other);
    let on_bf = t_obj.zone == Zone::Battlefield && t_obj.zcc == titan_zcc;
    let t_def = if on_bf { &t_obj.def } else { t_obj.lki_def.as_ref().unwrap_or(&t_obj.def) };
    let is_creature_type = |s: &str| !crate::card::NON_CREATURE_TYPES.contains(&s);

    let t_has_all = t_def.all_creature_types;
    let o_has_all = o_obj.def.all_creature_types;

    if on_bf {
        if let Some(replaced) = crate::rules::cards::set_subtypes(game, titan) {
            return replaced.iter().any(|s| is_creature_type(s) && game.has_subtype(other, s))
                || game.added_subtypes(titan).iter().any(|s| is_creature_type(s) && game.has_subtype(other, s))
                || t_obj.chosen_type.as_deref().is_some_and(|s| is_creature_type(s) && game.has_subtype(other, s));
        }
    }

    if t_has_all {
        return o_has_all
            || o_obj.def.subtypes.iter().any(|s| is_creature_type(s))
            || o_obj.creature_types.as_ref().is_some_and(|ts| ts.iter().any(|s| is_creature_type(s)))
            || o_obj.chosen_type.as_deref().is_some_and(is_creature_type)
            || game.added_subtypes(other).iter().any(|s| is_creature_type(s));
    }

    let mut t_types: Vec<&str> = Vec::new();
    if on_bf {
        if let Some(types) = t_obj.creature_types.as_ref() {
            t_types.extend(types.iter().map(String::as_str).filter(|&s| is_creature_type(s)));
        } else {
            t_types.extend(t_def.subtypes.iter().map(String::as_str).filter(|&s| is_creature_type(s)));
        }
        t_types.extend(game.added_subtypes(titan).into_iter().filter(|&s| is_creature_type(s)));
    } else {
        t_types.extend(t_def.subtypes.iter().map(String::as_str).filter(|&s| is_creature_type(s)));
        for (id, zcc, st) in &game.subtypes_while_there {
            if *id == titan && *zcc == titan_zcc && is_creature_type(st) {
                t_types.push(st.as_str());
            }
        }
    }
    if let Some(chosen) = t_obj.chosen_type.as_deref() {
        if is_creature_type(chosen) {
            t_types.push(chosen);
        }
    }

    if o_has_all {
        return !t_types.is_empty();
    }
    t_types.into_iter().any(|s| game.has_subtype(other, s))
}

/// Draws a card for each other creature you control that shares a creature type with Titan of Littjara, then discards
/// a card.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (titan, titan_zcc) = cx.source;
    let count = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            id != titan
                && game.obj(id).controller == you
                && game.has_type(id, CardType::Creature)
                && shares_creature_type(game, titan, titan_zcc, id)
        })
        .count();
    if count > 0 {
        dredge_or_draw(game, d, you, count);
        if d.stopped() {
            return None;
        }
    }
    discard(game, d, you, 1);
    if d.stopped() {
        return None;
    }
    Some(())
}
