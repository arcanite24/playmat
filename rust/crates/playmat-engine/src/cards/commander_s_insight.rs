//! Commander's Insight: "Target player draws X cards plus an additional card for each time they've cast a commander
//! from the command zone this game."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CommandersInsight.CommandersInsightEffect", apply)];

/// Target player draws X cards plus the total times they have cast a commander from the command zone this game.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(p) = cx.player(0) else {
        return Some(());
    };
    let casts: u32 = game.player(p).commander_casts.iter().map(|(_, n)| *n).sum();
    let total = (casts as i32 + cx.item.x).max(0) as usize;
    if total > 0 {
        draw(game, p, total);
    }
    Some(())
}
