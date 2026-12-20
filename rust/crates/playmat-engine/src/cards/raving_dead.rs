//! Raving Dead: "Deathtouch. At the beginning of combat on your turn, choose an opponent at random. Raving Dead attacks
//! that player this combat if able. Whenever Raving Dead deals combat damage to a player, that player loses half their
//! life, rounded down."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("RavingDead.RavingDeadDamageEffect", lose_half_life)];

/// Causes the damaged player to lose half their life, rounded down.
fn lose_half_life(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0) else { return Some(()) };
    if game.player(player).lost {
        return Some(());
    }
    let amount = game.player(player).life / 2;
    if amount > 0 {
        lose_life_by(game, player, amount, Some(cx.source_id()), false);
    }
    Some(())
}
