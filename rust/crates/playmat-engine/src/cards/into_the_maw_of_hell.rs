//! Into the Maw of Hell: "Destroy target land. Into the Maw of Hell deals 13 damage to target creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("IntoTheMawOfHell.IntoTheMawOfHellEffect", apply)];

/// Deals 13 damage to the second target (target creature) if it is still on the battlefield.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(creature) = cx.obj(1) else { return Some(()) };
    if game.obj(creature).zone == Zone::Battlefield {
        deal_damage(game, cx.source_id(), Target::Obj(creature), 13, false);
    }
    Some(())
}
