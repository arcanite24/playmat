//! Huntmaster of the Fells (Ravager of the Fells): "Whenever this creature transforms into Ravager of the Fells, it
//! deals 2 damage to target opponent or planeswalker and 2 damage to up to one target creature that player or that
//! planeswalker's controller controls."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("HuntmasterOfTheFells.RavagerOfTheFellsEffect", apply)];

/// Deals 2 damage to each legal target across all target groups.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    let targets: Vec<Target> = cx.legal.iter().flatten().copied().collect();
    for t in targets {
        deal_damage(game, src, t, 2, false);
    }
    Some(())
}
