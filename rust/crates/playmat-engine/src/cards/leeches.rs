//! Leeches: "Target player loses all poison counters. Leeches deals that much damage to that player."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Leeches.LeechesEffect", apply)];

/// Removes all poison counters from target player and deals that much damage to them.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.player(0) else { return Some(()) };
    let count = poison(game, target);
    if count > 0 {
        game.player_mut(target).counters.retain(|(k, _)| k != "poison");
        deal_damage(game, cx.source_id(), Target::Player(target), count, false);
    }
    Some(())
}
