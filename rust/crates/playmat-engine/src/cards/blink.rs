//! Blink: "I, III: Choose target creature. Its owner shuffles it into their library, then investigates."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Blink.BlinkEffect", apply).effects(&["new InvestigateEffect()"])];

/// Shuffle the target creature into its owner's library, then its owner investigates.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield || game.obj(target).phased_out {
        return Some(());
    }
    let owner = game.obj(target).owner;
    to_library(game, target, true);
    let mut library = game.player(owner).library.clone();
    game.rng.shuffle(&mut library);
    game.player_mut(owner).library = library;
    cx.run_as(game, d, cx.effects, owner);
    (!d.stopped()).then_some(())
}
