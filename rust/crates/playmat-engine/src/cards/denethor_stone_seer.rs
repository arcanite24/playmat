//! Denethor, Stone Seer: "{3}{R}, {T}, Sacrifice Denethor: Target player becomes the monarch. Denethor deals 3 damage to any target."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DenethorStoneSeer.DenethorStoneSeerEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if let Some(player) = cx.player(0) {
        set_monarch(game, player);
    }
    if let Some(target) = cx.target(1) {
        deal_damage(game, cx.source_id(), target, 3, false);
    }
    Some(())
}
