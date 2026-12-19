//! Eye of Singularity: "When this enchantment enters, destroy each permanent with the same name as another
//! permanent, except for basic lands. They can't be regenerated."

use super::*;
use std::collections::HashMap;

pub const HANDLERS: &[Handler] = &[Handler::effect("EyeOfSingularity.EyeOfSingularityETBEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, _cx: &EffectCx) -> Option<()> {
    let mut seen: HashMap<String, ObjId> = HashMap::new();
    let mut to_destroy: Vec<ObjId> = Vec::new();
    for id in game.battlefield.iter().copied().collect::<Vec<_>>() {
        if game.obj(id).phased_out || game.has_supertype(id, "BASIC") {
            continue;
        }
        let name = game.obj(id).name().to_string();
        if name.is_empty() {
            continue;
        }
        if let Some(&first) = seen.get(&name) {
            if !to_destroy.contains(&first) {
                to_destroy.push(first);
            }
            to_destroy.push(id);
        } else {
            seen.insert(name, id);
        }
    }
    for id in to_destroy {
        if game.obj(id).zone == Zone::Battlefield {
            destroy_with(game, id, false);
        }
    }
    Some(())
}
