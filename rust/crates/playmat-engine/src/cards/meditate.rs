//! Meditate: "Draw four cards. You skip your next turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Meditate.SpipTurnEffect", apply)];

/// Adds a skip-turn entry for the spell's controller.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    game.skip_turns.push(cx.controller());
    Some(())
}
