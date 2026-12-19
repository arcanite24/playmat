//! Eaten by Spiders: "Destroy target creature with flying and all Equipment attached to that creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("EatenBySpiders.EatenBySpidersEffect", apply)];

/// Destroys all Equipment attached to the target creature first, then destroys the creature itself.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let zcc = game.obj(target).zcc;
    let equipment: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| game.obj(p).attached_to == Some((target, zcc)) && game.has_subtype(p, "Equipment"))
        .collect();
    for e in equipment {
        if game.obj(e).zone == Zone::Battlefield {
            destroy(game, e);
        }
    }
    if game.obj(target).zone == Zone::Battlefield {
        destroy(game, target);
    }
    Some(())
}
