//! `SynchronizedEvictionCondition`: you control at least two creatures that share a creature type.

use super::*;
use std::collections::HashSet;

pub const HANDLERS: &[Handler] = &[Handler::condition("SynchronizedEvictionCondition", check)];

fn check(game: &Game, you: Seat, _source: ObjId) -> bool {
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| game.obj(id).controller == you && game.has_type(id, CardType::Creature))
        .collect();
    if creatures.len() < 2 {
        return false;
    }
    if creatures.iter().any(|&id| game.obj(id).def.all_creature_types) {
        return true;
    }
    let mut seen: HashSet<&str> = HashSet::new();
    for id in creatures {
        let mut mine: HashSet<&str> = HashSet::new();
        for s in &game.obj(id).def.subtypes {
            if !crate::card::NON_CREATURE_TYPES.contains(&s.as_str()) {
                mine.insert(s.as_str());
            }
        }
        for s in mine {
            if !seen.insert(s) {
                return true;
            }
        }
    }
    false
}
