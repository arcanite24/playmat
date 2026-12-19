//! Crimson Honor Guard: "At the beginning of each player's end step, Crimson Honor Guard deals 4 damage to that player
//! unless they control a commander."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CrimsonHonorGuard.CrimsonHonorGuardEffect", apply)];

/// Deals 4 damage to the active player if they do not control a phased-in commander permanent.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0).or(game.active) else { return Some(()) };
    let controls_commander = game.battlefield.iter().any(|&id| {
        let o = game.obj(id);
        !o.phased_out && o.controller == player && o.is_commander
    });
    if !controls_commander {
        deal_damage(game, cx.source_id(), Target::Player(player), 4, false);
    }
    Some(())
}
