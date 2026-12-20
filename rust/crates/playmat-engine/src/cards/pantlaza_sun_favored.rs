//! Pantlaza, Sun-Favored: "Whenever Pantlaza, Sun-Favored or another Dinosaur you control enters, you may discover X,
//! where X is that creature's toughness. Do this only once each turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PantlazaSunFavored.PantlazaSunFavoredEffect", apply)];

/// Discovers X, where X is the entering creature's toughness (current or last known, clamped to at least 0).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(entering) = cx.item.entering.or_else(|| cx.obj(0)) else { return Some(()) };
    let toughness = if game.obj(entering).zone == Zone::Battlefield {
        game.power_toughness(entering).1
    } else {
        cx.item
            .lki_toughness
            .or_else(|| game.obj(entering).toughness_lki)
            .unwrap_or_else(|| game.obj(entering).def.toughness)
    };
    if !discover(game, d, you, toughness.max(0)) {
        return None;
    }
    Some(())
}
