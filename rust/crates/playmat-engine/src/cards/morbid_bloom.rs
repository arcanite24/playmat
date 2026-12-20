//! Morbid Bloom: "Exile target creature card from a graveyard, then create X 1/1 green Saproling creature tokens,
//! where X is the exiled card's toughness."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("MorbidBloom.MorbidBloomEffect", apply).tokens(&["SaprolingToken"])];

/// Exiles the targeted creature card from a graveyard, then creates Saproling tokens equal to its toughness.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(card) = cx.obj(0) else { return Some(()) };
    let toughness = game.obj(card).def.toughness;
    game.move_to(card, Zone::Exile);
    if toughness >= 1 {
        cx.create_tokens(game, d, &cx.tokens[0], toughness);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
