//! Spreading Plague: "Whenever a creature enters, destroy all other creatures that share a color with it. They can't
//! be regenerated."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SpreadingPlague.SpreadingPlagueEffect", apply)];

/// Destroys (without regeneration) all other creatures on the battlefield that share a color with the entering
/// creature.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let creature = cx.obj(0).or(cx.item.entering).or_else(|| {
        cx.item.targets.first().and_then(|ts| ts.first()).and_then(|t| {
            if let Target::Obj(o) = t {
                Some(*o)
            } else {
                None
            }
        })
    });
    let Some(creature) = creature else { return Some(()) };
    let colors = if game.obj(creature).zone == Zone::Battlefield {
        game.colors(creature)
    } else if let Some(def) = &game.obj(creature).lki_def {
        def.colors.clone()
    } else {
        game.obj(creature).def.colors.clone()
    };
    if colors.is_empty() {
        return Some(());
    }
    let to_destroy: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| {
            p != creature
                && game.has_type(p, CardType::Creature)
                && game.colors(p).iter().any(|c| colors.contains(c))
        })
        .collect();
    for p in to_destroy {
        destroy_with(game, p, false);
    }
    Some(())
}
