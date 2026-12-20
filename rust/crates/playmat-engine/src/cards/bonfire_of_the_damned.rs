//! Bonfire of the Damned: "Bonfire of the Damned deals X damage to target player or planeswalker and each creature
//! that player or that planeswalker's controller controls."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BonfireOfTheDamned.BonfireOfTheDamnedEffect", apply)];

/// Deals X damage to the target player or planeswalker and to each creature that player or that planeswalker's
/// controller controls.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let damage = cx.item.x;
    if damage < 1 {
        return Some(());
    }
    let Some(target) = cx.target(0) else { return Some(()) };
    deal_damage(game, cx.source_id(), target, damage, false);
    let player = match target {
        Target::Player(p) => p,
        Target::Obj(o) => game.obj(o).controller,
    };
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| {
            !game.obj(p).phased_out && game.obj(p).controller == player && game.has_type(p, CardType::Creature)
        })
        .collect();
    for c in creatures {
        if game.obj(c).zone == Zone::Battlefield {
            deal_damage(game, cx.source_id(), Target::Obj(c), damage, false);
        }
    }
    Some(())
}
