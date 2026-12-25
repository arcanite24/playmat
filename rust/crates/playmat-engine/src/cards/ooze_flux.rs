//! Ooze Flux: "{1}{G}, Remove one or more +1/+1 counters from among creatures you control: Create an X/X green Ooze
//! creature token, where X is the number of +1/+1 counters removed this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("OozeFlux.OozeFluxCreateTokenEffect", apply)
    .args(&["text"])
    .tokens(&["OozeToken"])];

/// Creates an X/X green Ooze token where X is the number of +1/+1 counters removed to pay the cost.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let x = cx.item.x.max(0);
    if let Some(mut token) = cx.tokens.first().cloned() {
        token.power = x;
        token.toughness = x;
        cx.create_tokens(game, d, &token, 1);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
