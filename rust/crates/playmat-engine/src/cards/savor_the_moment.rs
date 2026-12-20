//! Savor the Moment: "Take an extra turn after this one. Skip the untap step of that turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SavorTheMoment.SkipNextUntapStepSourceControllerEffect", apply)];

/// Adds a turn modifier skipping the controller's next untap step.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    game.skip_untap_steps.push(cx.controller());
    Some(())
}
