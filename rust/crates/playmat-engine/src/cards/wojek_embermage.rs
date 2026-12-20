//! Wojek Embermage: "Radiance - {T}: Wojek Embermage deals 1 damage to target creature and each other creature that
//! shares a color with it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("WojekEmbermage.WojekEmbermageEffect", apply)];

/// Deals 1 damage to the targeted creature and each other creature on the battlefield that shares a color with it.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let target_colors = game.colors(target);
    let src = cx.source_id();
    for p in game.battlefield.iter().copied().collect::<Vec<_>>() {
        if game.has_type(p, CardType::Creature)
            && (p == target || game.colors(p).iter().any(|c| target_colors.contains(c)))
        {
            deal_damage(game, src, Target::Obj(p), 1, false);
        }
    }
    Some(())
}
