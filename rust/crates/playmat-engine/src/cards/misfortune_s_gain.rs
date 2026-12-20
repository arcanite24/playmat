//! Misfortune's Gain: "Destroy target creature. Its owner gains 4 life."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MisfortunesGain.MisfortunesGainEffect", apply)];

/// Destroys the targeted creature, then its owner gains 4 life.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let owner = game.obj(target).owner;
    destroy(game, target);
    gain_life(game, owner, 4);
    Some(())
}
