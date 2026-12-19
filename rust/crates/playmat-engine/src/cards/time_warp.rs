//! Time Warp: "Target player takes an extra turn after this one."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TimeWarp.TimeWarpEffect", apply)];

/// Queues an extra turn for the targeted player.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0) else { return Some(()) };
    game.extra_turns.push(player);
    Some(())
}
