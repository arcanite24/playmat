//! Bramble Sovereign: "Whenever another nontoken creature enters the battlefield, you may pay {1}{G}. If you do,
//! that creature's controller creates a token that's a copy of that creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BrambleSovereign.BrambleSovereignEffect", apply)];

/// The entering creature's controller creates a token copy of it (using the permanent or its last known info).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(of) = cx.obj(0) else {
        return Some(());
    };
    let controller = game.obj(of).controller;
    if game.player(controller).lost {
        return Some(());
    }
    token_copy(game, d, of, controller, None);
    if d.stopped() {
        return None;
    }
    Some(())
}
