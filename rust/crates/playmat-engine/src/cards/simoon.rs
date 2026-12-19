//! Simoon: "Simoon deals 1 damage to each creature target opponent controls."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Simoon.SimoonEffect", apply)];

/// Deals 1 damage to each creature controlled by the targeted opponent.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(opp) = cx.player(0) else {
        return Some(());
    };
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| game.obj(p).controller == opp && game.has_type(p, CardType::Creature))
        .collect();
    let src = cx.source_id();
    for c in creatures {
        if game.obj(c).zone == Zone::Battlefield {
            deal_damage(game, src, Target::Obj(c), 1, false);
        }
    }
    Some(())
}
