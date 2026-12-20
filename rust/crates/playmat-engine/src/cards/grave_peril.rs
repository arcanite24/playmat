//! Grave Peril: "When a nonblack creature enters, sacrifice Grave Peril. If you do, destroy that creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("GravePeril.GravePerilEffect", apply)];

/// Sacrifices Grave Peril if it is still on the battlefield; if sacrificed, destroys the triggering creature.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let zcc = game.obj(src).zcc;
    sacrifice(game, src);
    if game.obj(src).zone == Zone::Battlefield && game.obj(src).zcc == zcc {
        return Some(());
    }
    if let Some(target) = cx.obj(0) {
        if game.obj(target).zone == Zone::Battlefield {
            destroy(game, target);
        }
    }
    Some(())
}
