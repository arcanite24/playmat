//! Wedding Ring: "When Wedding Ring enters, if it was cast, target opponent creates a token that's a copy of it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("WeddingRing.WeddingRingEffect", apply)];

/// Target opponent creates a token copy of Wedding Ring (or its last known battlefield state).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0) else {
        return Some(());
    };
    let src = cx.source_id();
    token_copy_modified(game, d, src, player, 1, &|_: &mut CardDef| {});
    (!d.stopped()).then_some(())
}
