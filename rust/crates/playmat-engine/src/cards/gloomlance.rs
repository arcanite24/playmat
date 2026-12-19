//! Gloomlance: "Destroy target creature. If that creature was green or white, its controller discards a card."

use super::*;
use crate::card::Color;

pub const HANDLERS: &[Handler] = &[Handler::effect("Gloomlance.GloomlanceEffect", apply)];

/// Destroys the targeted creature, then has its controller discard a card if it was green or white.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let target_controller = game.obj(target).controller;
    let colors = game.colors(target);
    destroy(game, target);
    if colors.contains(&Color::G) || colors.contains(&Color::W) {
        discard(game, d, target_controller, 1);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
