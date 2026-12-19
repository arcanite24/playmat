//! Culling Dais: "{1}, Sacrifice Culling Dais: Draw a card for each charge counter on Culling Dais."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CullingDais.CullingDaisEffect", apply)];

/// draws a card for each charge counter on the source's last known battlefield state
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    let count = if cx.source_on_battlefield(game) {
        game.obj(src).counter("charge")
    } else {
        game.obj(src).lki_counters.iter().filter(|(n, _)| n == "charge").map(|(_, k)| *k).sum()
    };
    if count > 0 {
        draw(game, cx.controller(), count as usize);
    }
    Some(())
}
