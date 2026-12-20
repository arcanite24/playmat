//! Thieving Amalgam: "At the beginning of each opponent's upkeep, you manifest the top card of that player's
//! library."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ThievingAmalgam.ThievingAmalgamManifestEffect", apply)];

/// Manifests the top card of the active opponent's library under the controller's control.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target_player) = cx.player(0).or(game.active) else { return Some(()) };
    if let Some(top) = game.player(target_player).library.first().copied() {
        manifest(game, d, you, &[top], false);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
