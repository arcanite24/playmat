//! Eye of Singularity: "When this enchantment enters, destroy each permanent with the same name as another
//! permanent, except for basic lands. They can't be regenerated."

use super::*;
use std::collections::HashMap;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("EyeOfSingularity.EyeOfSingularityETBEffect", apply),
    Handler::trigger(
        "EyeOfSingularity.EyeOfSingularityTriggeredAbility",
        "new EntersBattlefieldAllTriggeredAbility(Zone.BATTLEFIELD, new EyeOfSingularityTriggeredEffect(), StaticFilters.FILTER_PERMANENT, false, SetTargetPointer.PERMANENT)",
        other_nonbasic_entered,
    ),
    Handler::effect("EyeOfSingularity.EyeOfSingularityTriggeredEffect", destroy_same_name),
];

fn other_nonbasic_entered(game: &Game, item: &StackItem) -> bool {
    let Some(Target::Obj(id)) = item.targets.first().and_then(|v| v.first()) else {
        return false;
    };
    *id != item.card && !game.has_supertype(*id, "BASIC")
}

fn destroy_same_name(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(etb) = cx.obj(0).or_else(|| match cx.item.targets.first().and_then(|v| v.first()) {
        Some(Target::Obj(id)) => Some(*id),
        _ => None,
    }) else {
        return Some(());
    };
    let o = game.obj(etb);
    let name = if o.zone == Zone::Battlefield {
        o.name().to_string()
    } else {
        o.lki_def.as_ref().unwrap_or(&o.def).name.clone()
    };
    if name.is_empty() {
        return Some(());
    }
    let to_destroy: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            id != etb && !game.obj(id).phased_out && !game.has_supertype(id, "BASIC") && game.obj(id).name() == name
        })
        .collect();
    for id in to_destroy {
        if game.obj(id).zone == Zone::Battlefield {
            destroy_with(game, id, false);
        }
    }
    Some(())
}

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
