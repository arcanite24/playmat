//! Brightflame: "Radiance: Brightflame deals X damage to target creature and each other creature that shares a color
//! with it. You gain life equal to the damage dealt this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Brightflame.BrightflameEffect", apply)];

/// Deals X damage to the target creature and each other creature sharing a color with it, then gains that much life.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let amount = cx.item.x;
    let target_colors = game.colors(target);
    let mut damage_dealt = deal_damage(game, cx.source_id(), Target::Obj(target), amount, false);
    for p in game.battlefield.iter().copied().collect::<Vec<_>>() {
        if p == target
            || game.obj(p).zone != Zone::Battlefield
            || game.obj(p).phased_out
            || !game.has_type(p, CardType::Creature)
        {
            continue;
        }
        if game.colors(p).iter().any(|c| target_colors.contains(c)) {
            damage_dealt += deal_damage(game, cx.source_id(), Target::Obj(p), amount, false);
        }
    }
    if damage_dealt > 0 {
        gain_life(game, cx.controller(), damage_dealt);
    }
    Some(())
}
