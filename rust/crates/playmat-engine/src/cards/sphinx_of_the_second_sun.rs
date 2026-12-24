//! Sphinx of the Second Sun: "Flying. At the beginning of your postcombat main phase, there is an additional beginning
//! phase after this phase."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SphinxOfTheSecondSun.SphinxOfTheSecondSunEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let already = game
        .extra_phases
        .iter()
        .any(|(s, step, after, _)| *s == you && *step == Step::Untap && *after == Some(Step::PostcombatMain));
    let after = if already { Some(Step::Untap) } else { Some(Step::PostcombatMain) };
    game.extra_phases.push((you, Step::Untap, after, false));
    Some(())
}
