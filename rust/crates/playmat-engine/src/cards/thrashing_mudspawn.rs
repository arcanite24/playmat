//! Thrashing Mudspawn: "Whenever Thrashing Mudspawn is dealt damage, you lose that much life. Morph {1}{B}{B}"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ThrashingMudspawn.ThrashingMudspawnEffect", apply)];

/// Causes the controller to lose life equal to the damage dealt to Thrashing Mudspawn.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let amount = cx.item.x;
    if amount > 0 {
        lose_life_by(game, cx.controller(), amount, Some(cx.source_id()), false);
    }
    Some(())
}
