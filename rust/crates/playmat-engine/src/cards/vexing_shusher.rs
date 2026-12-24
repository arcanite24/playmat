//! Vexing Shusher: "Vexing Shusher can't be countered. {R/G}: Target spell can't be countered."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("VexingShusher.VexingShusherCantCounterTargetEffect", apply)];

/// Marks the targeted spell on the stack as uncounterable.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if let Some(spell) = cx.obj(0) {
        if game.obj(spell).zone == Zone::Stack {
            game.obj_mut(spell).uncounterable = true;
        }
    }
    Some(())
}
