//! Shadow of the Second Sun: "Enchant player. At the beginning of enchanted player's postcombat main phase, there is
//! an additional beginning phase after this phase."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ShadowOfTheSecondSun.ShadowOfTheSecondSunTargetEffect", apply)];

/// Adds an additional beginning phase after the current phase for the enchanted player.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0) else { return Some(()) };
    game.extra_phases.push((player, Step::Untap, None, false));
    Some(())
}
