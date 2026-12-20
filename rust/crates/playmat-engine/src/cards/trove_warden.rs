//! Trove Warden: "When Trove Warden dies, put each permanent card exiled with it onto the battlefield under the
//! control of that card's owner."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TroveWarden.TroveWardenEffect", apply)];

/// Returns all non-token cards exiled with Trove Warden to the battlefield under their owners' control.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    return_from_exile_for_source(game, d, cx.source, "battlefield");
    if d.stopped() {
        return None;
    }
    Some(())
}
