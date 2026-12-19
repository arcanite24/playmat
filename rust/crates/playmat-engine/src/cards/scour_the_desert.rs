//! Scour the Desert: "Exile target creature card from your graveyard. Create X 1/1 white Bird creature tokens with
//! flying, where X is the exiled card's toughness."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("ScourTheDesert.ScourTheDesertEffect", apply).tokens(&["BirdToken"])];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(c) = cx.obj(0) else { return Some(()) };
    let toughness = game.power_toughness(c).1;
    game.move_to(c, Zone::Exile);
    if toughness > 0 {
        cx.create_tokens(game, d, &cx.tokens[0], toughness);
    }
    Some(())
}
