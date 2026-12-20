//! Acolyte Hybrid: "Heavy Rock Cutter - Whenever Acolyte Hybrid attacks, destroy up to one target artifact. If an
//! artifact is destroyed this way, its controller draws a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("AcolyteHybrid.AcolyteHybridEffect", apply)];

/// Destroys the target artifact; if it was destroyed, its controller draws a card.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    let obj = game.obj(target);
    if obj.zone != Zone::Battlefield || obj.phased_out {
        return Some(());
    }
    let (zcc, controller) = (obj.zcc, obj.controller);
    destroy(game, target);
    let after = game.obj(target);
    if after.zone != Zone::Battlefield || after.zcc != zcc {
        draw(game, controller, 1);
    }
    Some(())
}
