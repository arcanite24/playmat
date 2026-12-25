//! Infinite Diversity: "Federation - Exile target instant or sorcery card from a graveyard. Copy that card X times,
//! where X is the number of creature types among non-Borg creatures you control. You may cast the copies without
//! paying their mana costs. Exile Infinite Diversity."

use super::*;
use std::collections::HashSet;

pub const HANDLERS: &[Handler] = &[Handler::effect("InfiniteDiversity.InfiniteDiversityEffect", apply)];

/// Exiles the target instant or sorcery card from a graveyard, creates X copies in exile (where X is the number of
/// distinct creature types among non-Borg creatures the controller controls), and lets the controller cast each copy
/// without paying its mana cost.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let ctrl = cx.controller();
    let Some(card) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    let copy_def = game.obj(card).copiable();
    game.move_to(card, Zone::Exile);
    let federation_count = count_federation_types(game, ctrl);
    let mut copies = Vec::with_capacity(federation_count);
    for _ in 0..federation_count {
        let copy = game.create_obj(copy_def.clone(), ctrl, Zone::Exile);
        game.obj_mut(copy).token = true;
        Arc::make_mut(&mut game.exile).push(copy);
        copies.push(copy);
    }
    for copy in copies {
        if !choose_use(game, d, ctrl, "Cast the copied card?")? {
            continue;
        }
        if game.obj(copy).zone == Zone::Exile {
            cast_allowed_with(game, d, ctrl, copy, true);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}

/// Counts distinct creature types among non-Borg creatures controlled by `ctrl`.
fn count_federation_types(game: &Game, ctrl: Seat) -> usize {
    let mut types: HashSet<String> = HashSet::new();
    for id in game.battlefield.iter().copied() {
        let ob = game.obj(id);
        if ob.phased_out || ob.controller != ctrl || !game.has_type(id, CardType::Creature) {
            continue;
        }
        if game.has_subtype(id, "Borg") || ob.def.all_creature_types {
            continue;
        }
        let base: &[String] = match ob.creature_types.as_deref() {
            Some(ct) => ct,
            None => &ob.def.subtypes,
        };
        for s in base {
            if !crate::card::NON_CREATURE_TYPES.contains(&s.as_str()) && game.has_subtype(id, s) {
                types.insert(s.clone());
            }
        }
        for s in game.added_subtypes(id) {
            if !crate::card::NON_CREATURE_TYPES.contains(&s) && game.has_subtype(id, s) {
                types.insert(s.to_string());
            }
        }
    }
    types.len()
}
