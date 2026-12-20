//! `AddExtraTurnTargetEffect`: target player takes an extra turn after this one.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("AddExtraTurnTargetEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0) else { return Some(()) };
    game.extra_turns.push(player);
    Some(())
}
