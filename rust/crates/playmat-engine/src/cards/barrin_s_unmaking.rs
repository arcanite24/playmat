//! Barrin's Unmaking: "Return target permanent to its owner's hand if that permanent shares a color with the most
//! common color among all permanents or a color tied for most common."

use super::*;
use crate::card::Color;

pub const HANDLERS: &[Handler] = &[Handler::effect("BarrinsUnmaking.BarrinsUnmakingEffect", apply)];

/// Checks `MostCommonColorCondition` against the target permanent's colors and returns it to its owner's hand if it
/// matches.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(perm) = cx.obj(0) else { return Some(()) };
    if game.obj(perm).zone != Zone::Battlefield {
        return Some(());
    }
    let mut counts = [0usize; 5];
    for &id in game.battlefield.iter() {
        let cols = game.colors(id);
        for c in Color::ALL {
            if cols.contains(&c) {
                counts[c.index()] += 1;
            }
        }
    }
    let max = counts.into_iter().max().unwrap_or(0);
    if max > 0 && game.colors(perm).into_iter().any(|c| counts[c.index()] == max) {
        game.move_to(perm, Zone::Hand);
    }
    Some(())
}
