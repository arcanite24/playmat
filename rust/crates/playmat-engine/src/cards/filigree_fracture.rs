//! Filigree Fracture: "Destroy target artifact or enchantment. If that permanent was blue or black, draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("FiligreeFracture.FiligreeFractureEffect", apply)];

/// Destroys the target permanent (matching Java's `noRegen = true`), then draws a card if it was blue or black.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(p) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(p).zone != Zone::Battlefield {
        return Some(());
    }
    let colors = game.colors(p);
    let was_blue_or_black = colors.contains(&Color::U) || colors.contains(&Color::B);
    destroy_with(game, p, false);
    if was_blue_or_black {
        dredge_or_draw(game, d, cx.controller(), 1);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
