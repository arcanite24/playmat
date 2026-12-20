//! Marcus, Mutant Mayor: "Whenever a creature you control deals combat damage to a player, draw a card if that
//! creature has a +1/+1 counter on it. If it doesn't, put a +1/+1 counter on it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MarcusMutantMayor.MarcusMutantMayorEffect", apply)];

/// Draws a card if the damaging creature still on the battlefield has a +1/+1 counter on it; otherwise puts a +1/+1
/// counter on it.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(perm) = cx.obj(0) else { return Some(()) };
    if game.obj(perm).zone != Zone::Battlefield {
        return Some(());
    }
    if game.obj(perm).counter("+1/+1") >= 1 {
        draw(game, you, 1);
    } else {
        put_counters(game, perm, "+1/+1", 1, you);
    }
    Some(())
}
