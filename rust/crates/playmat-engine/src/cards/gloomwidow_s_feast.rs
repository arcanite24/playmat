//! Gloomwidow's Feast: "Destroy target creature with flying. If that creature was blue or black, create a 1/2 green
//! Spider creature token with reach."

use super::*;
use crate::card::Color;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("GloomwidowsFeast.GloomwidowsFeastEffect", apply).tokens(&["SpiderToken"])];

/// Destroys the targeted creature with flying, then creates a Spider token if it was blue or black.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let colors = game.colors(target);
    destroy(game, target);
    if colors.contains(&Color::U) || colors.contains(&Color::B) {
        cx.create_tokens(game, d, &cx.tokens[0], 1);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
