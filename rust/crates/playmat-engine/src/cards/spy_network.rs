//! Spy Network: "Look at target player's hand, the top card of that player's library, and any face-down creatures they
//! control. Look at the top four cards of your library, then put them back in any order."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SpyNetwork.SpyNetworkLookAtTargetPlayerHandEffect", apply)];

fn apply(_game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(_target_player) = cx.player(0) else { return Some(()) };
    Some(())
}
