//! Sensei's Divining Top: "{T}: Draw a card, then put Sensei's Divining Top on top of its owner's library."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SenseisDiviningTop.SenseisDiviningTopEffect", apply)];

/// Puts Sensei's Divining Top on top of its owner's library if it is still on the battlefield.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if cx.source_on_battlefield(game) {
        to_library(game, cx.source_id(), true);
    }
    Some(())
}
