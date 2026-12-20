//! Wurmcalling: "Create an X/X green Wurm creature token."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("Wurmcalling.WurmcallingEffect", apply).tokens(&["WurmCallingWurmToken"])];

/// Creates an X/X green Wurm creature token.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let x = cx.item.x;
    let mut token = cx.tokens[0].clone();
    token.power = x;
    token.toughness = x;
    cx.create_tokens(game, d, &token, 1);
    Some(())
}
