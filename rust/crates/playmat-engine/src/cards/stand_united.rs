//! Stand United: "Target creature gets +2/+2 until end of turn. If it's an Ally, scry 2."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("StandUnited.StandUnitedEffect", apply)];

/// Scries 2 if the target creature is still on the battlefield and is an Ally.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone == Zone::Battlefield && game.has_subtype(target, "Ally") {
        let rule = item_rule(game, cx.item);
        if !scry(game, d, cx.controller(), 2, &rule) {
            return None;
        }
    }
    Some(())
}
