//! Worst Fears: "You control target player during that player's next turn. Exile Worst Fears."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ControlTargetPlayerNextTurnEffect", apply)];

/// Queues control of target player for their next turn if they are not the spell's controller (matches Java's
/// `ControlTargetPlayerNextTurnEffect.apply`).
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target) = cx.player(0) else { return Some(()) };
    if target != you {
        game.control_next_turn.push((target, you));
    }
    Some(())
}
