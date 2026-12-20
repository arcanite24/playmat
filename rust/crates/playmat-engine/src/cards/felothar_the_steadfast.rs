//! Felothar the Steadfast: "{3}, {T}, Sacrifice another creature: Draw cards equal to the sacrificed creature's
//! toughness, then discard cards equal to its power."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("FelotharTheSteadfast.FelotharTheSteadfastEffect", apply)];

/// Draws cards equal to the sacrificed creature's toughness, runs state-based actions, then discards cards equal to its
/// power.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if cx.item.sacrificed.is_empty() {
        return Some(());
    }
    let controller = cx.controller();
    let power = cx.item.sacrificed_stats[0];
    let toughness = cx.item.sacrificed_stats[1];
    if toughness > 0 {
        draw(game, controller, toughness as usize);
    }
    state_based_actions(game);
    if power > 0 {
        discard(game, d, controller, power);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
