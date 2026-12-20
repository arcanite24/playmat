//! Devastating Summons: "Create two X/X red Elemental creature tokens."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DevastatingSummons.DevastatingSummonsEffect", apply)
    .tokens(&["DevastatingSummonsElementalToken"])];

/// Creates two X/X red Elemental creature tokens using the spell's X value.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let x = cx.item.x;
    let mut token = cx.tokens[0].clone();
    token.power = x;
    token.toughness = x;
    cx.create_tokens(game, d, &token, 2);
    (!d.stopped()).then_some(())
}
