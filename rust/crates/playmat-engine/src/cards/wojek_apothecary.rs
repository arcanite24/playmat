//! Wojek Apothecary: "Radiance - {T}: Prevent the next 1 damage that would be dealt to target creature and each
//! other creature that shares a color with it this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("WojekApothecary.WojekApothecaryEffect", apply)];

/// Adds a 1-damage prevention shield for this turn to the targeted creature and every other creature sharing a color
/// with it.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let src = cx.source_id();
    let target_colors = game.colors(target);
    let creatures: Vec<(ObjId, u32)> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| {
            game.has_type(p, CardType::Creature)
                && game.colors(p).iter().any(|c| target_colors.contains(c))
        })
        .map(|p| (p, game.obj(p).zcc))
        .collect();
    for (p, zcc) in creatures {
        game.prevent_to_target.push((Target::Obj(p), zcc, 1, false, src));
    }
    Some(())
}
