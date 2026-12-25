//! Y'shtola Rhul: "At the beginning of your end step, exile target creature you control, then return it to the
//! battlefield under its owner's control. Then if it's the first end step of the turn, there is an additional end
//! step after this step."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("YshtolaRhul.YshtolaRhulEffect", apply)];

/// If this is the first end step of the turn, schedule an additional end step after this step.
fn apply(game: &mut Game, _d: &mut dyn Decider, _cx: &EffectCx) -> Option<()> {
    let Some(active) = game.active else {
        return Some(());
    };
    if game.step != Some(Step::EndTurn) {
        return Some(());
    }
    let already_extra = game.extra_phases.iter().any(|&(_, s, _, _)| s == Step::EndTurn);
    if !already_extra {
        game.extra_phases.push((active, Step::EndTurn, None, false));
    }
    Some(())
}
