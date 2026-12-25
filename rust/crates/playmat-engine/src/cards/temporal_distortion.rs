//! Temporal Distortion: "At the beginning of each player's upkeep, remove all hourglass counters from permanents
//! that player controls."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("TemporalDistortion.TemporalDistortionRemovalEffect", apply)];

/// Removes all hourglass counters from permanents controlled by the active player.
fn apply(game: &mut Game, _d: &mut dyn Decider, _cx: &EffectCx) -> Option<()> {
    let Some(active) = game.active else { return Some(()) };
    let perms: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| game.obj(id).controller == active)
        .collect();
    for id in perms {
        game.obj_mut(id).counters.retain(|(k, _)| k != "hourglass");
    }
    Some(())
}
