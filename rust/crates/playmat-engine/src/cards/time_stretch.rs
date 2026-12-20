//! Time Stretch: "Target player takes two extra turns after this one."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TimeStretch.TimeStretchEffect", apply)];

/// Schedules two extra turns for the target player after the current turn.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.player(0) else { return Some(()) };
    if !game.player(target).lost {
        game.extra_turns.push(target);
        game.extra_turns.push(target);
    }
    Some(())
}
