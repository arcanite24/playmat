//! Skred: "Skred deals damage to target creature equal to the number of snow permanents you control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Skred.SkredDamageEffect", apply)];

/// Deals damage to the targeted creature equal to the number of snow permanents its controller controls.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let amount = game
        .battlefield
        .iter()
        .filter(|&&p| game.obj(p).controller == you && game.has_supertype(p, "SNOW"))
        .count() as i32;
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    if amount > 0 && game.obj(target).zone == Zone::Battlefield {
        deal_damage(game, cx.source_id(), Target::Obj(target), amount, false);
    }
    Some(())
}
