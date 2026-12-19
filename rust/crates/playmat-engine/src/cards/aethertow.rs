//! Aethertow: "Put target attacking or blocking creature on top of its owner's library. Conspire"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Aethertow.AethertowEffect", apply)];

/// Put the target creature on top of its owner's library if it is still on the battlefield.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield || game.obj(target).phased_out {
        return Some(());
    }
    to_library(game, target, true);
    Some(())
}
