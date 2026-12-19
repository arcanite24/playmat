//! Pulling Teeth: "Clash with an opponent. If you win, target player discards two cards. Otherwise, that player
//! discards a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PullingTeeth.PullingTeethEffect", apply)];

/// Clashes with an opponent; target player discards two cards if the controller wins, otherwise one.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let (won, _) = do_clash(game, d, cx.controller(), cx.source)?;
    let amount = if won { 2 } else { 1 };
    if let Some(player) = cx.player(0) {
        discard(game, d, player, amount);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
