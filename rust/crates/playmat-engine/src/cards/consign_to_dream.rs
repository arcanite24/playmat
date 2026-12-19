//! Consign to Dream: "Return target permanent to its owner's hand. If that permanent is red or green, put it on top
//! of its owner's library instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ConsignToDream.ConsignToDreamEffect", apply)];

/// Puts the target permanent on top of its owner's library if it is red or green, otherwise returns it to its
/// owner's hand.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let colors = game.colors(target);
    if colors.contains(&crate::card::Color::R) || colors.contains(&crate::card::Color::G) {
        to_library(game, target, true);
    } else {
        game.move_to(target, Zone::Hand);
    }
    Some(())
}
