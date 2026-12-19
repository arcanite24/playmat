//! Ether Well: "Put target creature on top of its owner's library. If that creature is red, you may put it on the
//! bottom of its owner's library instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("EtherWell.EtherWellEffect", apply)];

/// Puts target creature on top of its owner's library, or on the bottom if it is red and the controller chooses to.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    if game.colors(target).contains(&Color::R) {
        let message = format!("Put {} on the bottom of its owner's library?", log::object(game, target));
        if choose_use(game, d, you, &message)? {
            to_library(game, target, false);
            return Some(());
        }
    }
    to_library(game, target, true);
    Some(())
}
