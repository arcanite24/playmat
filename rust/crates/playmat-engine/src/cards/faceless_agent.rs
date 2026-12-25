//! Faceless Agent: "Changeling. When Faceless Agent enters the battlefield, seek a creature card of the most
//! prevalent creature type in your library."

use super::*;
use std::collections::HashMap;

pub const HANDLERS: &[Handler] = &[Handler::effect("FacelessAgent.FacelessAgentEffect", apply)];

fn is_creature_type(s: &str) -> bool {
    !crate::card::NON_CREATURE_TYPES.contains(&s)
}

fn has_any_creature_type(game: &Game, id: ObjId) -> bool {
    let o = game.obj(id);
    o.def.all_creature_types
        || o.def.subtypes.iter().any(|s| is_creature_type(s))
        || o.creature_types.as_ref().is_some_and(|ts| ts.iter().any(|s| is_creature_type(s)))
}

/// Counts non-changeling creature subtypes in the controller's library and seeks a random creature card of any
/// tied-most-prevalent creature type (or any creature card with a creature type if only changelings are present).
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let library = game.player(you).library.clone();
    let any_typed: Vec<ObjId> = library
        .iter()
        .copied()
        .filter(|&id| game.has_type(id, CardType::Creature) && has_any_creature_type(game, id))
        .collect();
    if any_typed.is_empty() {
        return Some(());
    }
    let mut counts: HashMap<String, usize> = HashMap::new();
    for &id in &library {
        let o = game.obj(id);
        if o.def.all_creature_types {
            continue;
        }
        let mut seen = Vec::new();
        for s in o.def.subtypes.iter().filter(|s| is_creature_type(s)) {
            if !seen.contains(s) {
                seen.push(s.clone());
                *counts.entry(s.clone()).or_insert(0) += 1;
            }
        }
    }
    let matches: Vec<ObjId> = if counts.is_empty() {
        any_typed
    } else {
        let max = counts.values().copied().max().unwrap_or(0);
        let top_types: Vec<String> =
            counts.into_iter().filter_map(|(k, v)| (v == max).then_some(k)).collect();
        library
            .iter()
            .copied()
            .filter(|&id| {
                game.has_type(id, CardType::Creature)
                    && (game.obj(id).def.all_creature_types
                        || top_types.iter().any(|t| game.has_subtype(id, t)))
            })
            .collect()
    };
    if matches.is_empty() {
        return Some(());
    }
    let idx = if matches.len() > 1 { game.rng.next_int_bound(matches.len() as i32) as usize } else { 0 };
    game.move_to(matches[idx], Zone::Hand);
    Some(())
}
