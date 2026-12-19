//! Channeled Force: "As an additional cost to cast this spell, discard X cards. Target player draws X cards.
//! Channeled Force deals X damage to up to one target creature or planeswalker."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ChanneledForce.ChanneledForceEffect", apply)];

/// Has the target player draw X cards, then deals X damage to the second target (if still legal).
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let x = cx.item.x;
    if x == 0 {
        return Some(());
    }
    if let Some(p) = cx.player(0) {
        draw(game, p, x.max(0) as usize);
    }
    if let Some(t) = cx.target(1) {
        deal_damage(game, cx.source_id(), t, x, false);
    }
    Some(())
}
