//! Rite of Consumption: "As an additional cost to cast this spell, sacrifice a creature. Rite of Consumption deals
//! damage equal to the sacrificed creature's power to target player or planeswalker. You gain life equal to the damage
//! dealt this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("RiteOfConsumption.RiteOfConsumptionEffect", apply)];

/// Deals damage equal to the sacrificed creature's power to the target; if damage was dealt, gains that much life.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if cx.item.sacrificed.is_empty() {
        return Some(());
    }
    let damage = cx.item.sacrificed_stats[0];
    if damage > 0 {
        if let Some(target) = cx.target(0) {
            let dealt = deal_damage(game, cx.source_id(), target, damage, false);
            if dealt > 0 {
                gain_life(game, cx.controller(), damage);
            }
        }
    }
    Some(())
}
