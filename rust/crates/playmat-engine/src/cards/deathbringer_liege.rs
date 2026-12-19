//! Deathbringer Liege: "Whenever you cast a black spell, you may destroy target creature if it's tapped."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DeathbringerLiege.DeathbringerLiegeEffect", apply)];

/// Destroys the target creature (allowing regeneration) only if it is tapped.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(perm) = cx.obj(0) else { return Some(()) };
    if game.obj(perm).zone == Zone::Battlefield && game.obj(perm).tapped {
        destroy(game, perm);
    }
    Some(())
}
