//! Cleansing Beam: "Radiance - This spell deals 2 damage to target creature and each other creature that shares
//! a color with it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CleansingBeam.CleansingBeamEffect", apply)];

/// Deals 2 damage to the target creature and each other creature sharing a color with it.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let colors = game.colors(target);
    let src = cx.source_id();
    deal_damage(game, src, Target::Obj(target), 2, false);
    for p in game.battlefield.iter().copied().collect::<Vec<_>>() {
        if p != target && !game.obj(p).phased_out && game.has_type(p, CardType::Creature) {
            let p_colors = game.colors(p);
            if p_colors.iter().any(|c| colors.contains(c)) {
                deal_damage(game, src, Target::Obj(p), 2, false);
            }
        }
    }
    Some(())
}
