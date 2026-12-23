//! Graxiplon: `GraxiplonCondition` is true when there is no defending player or defending player controls fewer than
//! three creatures sharing a creature type.

use super::*;
use std::collections::HashMap;

pub const HANDLERS: &[Handler] = &[Handler::condition(
    "Graxiplon.GraxiplonCondition",
    fewer_than_three_shared,
)];

fn fewer_than_three_shared(game: &Game, _you: Seat, source: ObjId) -> bool {
    let Some(def) = game.obj(source).attacking else {
        return true;
    };
    let mut counts: HashMap<String, usize> = HashMap::new();
    let mut changelings: usize = 0;
    for &id in game.battlefield.iter() {
        let o = game.obj(id);
        if o.controller != def || !game.has_type(id, CardType::Creature) {
            continue;
        }
        if o.def.all_creature_types {
            changelings += 1;
            continue;
        }
        let mut seen: Vec<String> = Vec::new();
        if let Some(types) = o.creature_types.as_ref() {
            for s in types {
                if !crate::card::NON_CREATURE_TYPES.contains(&s.as_str()) && !seen.contains(s) {
                    seen.push(s.clone());
                }
            }
        } else {
            for s in &o.def.subtypes {
                if !crate::card::NON_CREATURE_TYPES.contains(&s.as_str()) && !seen.contains(s) {
                    seen.push(s.clone());
                }
            }
        }
        for s in game.added_subtypes(id) {
            if !crate::card::NON_CREATURE_TYPES.contains(&s) && !seen.iter().any(|x| x == s) {
                seen.push(s.to_string());
            }
        }
        for s in seen {
            *counts.entry(s).or_insert(0) += 1;
        }
    }
    let max_shared = counts.values().copied().max().unwrap_or(0) + changelings;
    max_shared < 3
}
