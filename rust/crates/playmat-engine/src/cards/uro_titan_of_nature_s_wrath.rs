//! Uro, Titan of Nature's Wrath: "When Uro enters the battlefield, sacrifice it unless it escaped."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("UroTitanOfNaturesWrath.UroTitanOfNaturesWrathEffect", apply)];

/// Sacrifices Uro if it is still on the battlefield and did not escape.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if cx.source_on_battlefield(game) && !game.obj(cx.source_id()).escaped {
        sacrifice(game, cx.source_id());
    }
    Some(())
}
