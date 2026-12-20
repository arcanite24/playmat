//! Dinosaur Egg: "Evolve. When this creature dies, you may discover X, where X is its toughness."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DinosaurEgg.DinosaurEggEffect", apply)];

/// Discovers X, where X is the source permanent's current or last known toughness (clamped to at least 0).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let toughness = if cx.source_on_battlefield(game) {
        game.power_toughness(src).1
    } else {
        cx.item
            .lki_toughness
            .or_else(|| game.obj(src).toughness_lki)
            .unwrap_or_else(|| game.obj(src).def.toughness)
    };
    if !discover(game, d, you, toughness.max(0)) {
        return None;
    }
    Some(())
}
