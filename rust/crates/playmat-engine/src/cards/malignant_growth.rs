//! Malignant Growth: "Cumulative upkeep {1}. At the beginning of your upkeep, put a growth counter on Malignant
//! Growth. At the beginning of each opponent's draw step, that player draws an additional card for each growth counter
//! on Malignant Growth, then Malignant Growth deals damage to that player equal to the number of cards they drew this
//! way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MalignantGrowth.MalignantGrowthEffect", apply)];

/// Has the active player draw a card for each growth counter on the source, then deals that much damage to them.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = game.active else { return Some(()) };
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let src = cx.source_id();
    let counters = game.obj(src).counter("growth");
    if counters <= 0 {
        return Some(());
    }
    let drawn_before = game.player(player).drawn;
    dredge_or_draw(game, d, player, counters as usize);
    if d.stopped() {
        return None;
    }
    let drew = game.player(player).drawn.saturating_sub(drawn_before) as i32;
    if drew > 0 {
        deal_damage(game, src, Target::Player(player), drew, false);
    }
    Some(())
}
