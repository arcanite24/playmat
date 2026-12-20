//! Survivor's Med Kit: "RadAway -- Target player loses all rad counters. Sacrifice this artifact."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SurvivorsMedKit.SurvivorsMedKitEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(p) = cx.player(0) else { return Some(()) };
    game.player_mut(p).counters.retain(|(n, _)| n != "rad");
    Some(())
}
