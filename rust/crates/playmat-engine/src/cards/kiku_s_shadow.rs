//! Kiku's Shadow: "Target creature deals damage to itself equal to its power."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("KikusShadow.KikusShadowEffect", apply)];

/// Deals damage to the target creature equal to its power, using Kiku's Shadow as the damage source to match XMage's
/// `targetCreature.damage(power, source.getSourceId(), ...)`.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(target).zone == Zone::Battlefield {
        let power = game.power_toughness(target).0;
        if power > 0 {
            deal_damage(game, cx.source_id(), Target::Obj(target), power, false);
        }
    }
    Some(())
}
