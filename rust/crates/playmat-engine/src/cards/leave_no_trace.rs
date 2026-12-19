//! Leave No Trace: "Radiance - Destroy target enchantment and each other enchantment that shares a color with it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("LeaveNoTrace.LeaveNoTraceEffect", apply)];

/// Destroys the targeted enchantment and every other active enchantment sharing a color with it.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let colors = game.colors(target);
    destroy(game, target);
    let enchantments: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| !game.obj(p).phased_out && game.has_type(p, CardType::Enchantment))
        .collect();
    for p in enchantments {
        if game.colors(p).iter().any(|c| colors.contains(c)) {
            destroy(game, p);
        }
    }
    Some(())
}
