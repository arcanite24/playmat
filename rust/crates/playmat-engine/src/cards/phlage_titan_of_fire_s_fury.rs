//! Phlage, Titan of Fire's Fury: "When Phlage enters, sacrifice it unless it escaped."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PhlageTitanOfFiresFury.PhlageTitanOfFiresFuryEffect", apply)];

/// Sacrifices this creature if it is still the permanent on the battlefield and was not cast with escape.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    if game.obj(cx.source_id()).escaped {
        return Some(());
    }
    sacrifice(game, cx.source_id());
    Some(())
}
