//! Whispering Specter: "Whenever Whispering Specter deals combat damage to a player, you may sacrifice it. If you do,
//! that player discards a card for each poison counter they have."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("WhisperingSpecter.WhisperingSpecterEffect", apply)];

/// Makes the targeted player discard a card for each poison counter they have.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0) else {
        return Some(());
    };
    let poison: i32 =
        game.player(player).counters.iter().filter(|(k, _)| k == "poison").map(|(_, c)| *c).sum();
    if poison > 0 {
        discard(game, d, player, poison);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
