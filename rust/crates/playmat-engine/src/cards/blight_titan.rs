//! Blight Titan: "Whenever Blight Titan enters or attacks, mill two cards, then incubate X, where X is the number of
//! creature cards in your graveyard."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("BlightTitan.BlightTitanEffect", apply).tokens(&["IncubatorToken"])];

/// Incubates X, where X is the number of creature cards in the controller's graveyard.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let count = game
        .player(you)
        .graveyard
        .iter()
        .filter(|&&c| game.has_type(c, CardType::Creature))
        .count() as i32;
    let e = EffectDef::IncubateEffect { amount: count, token: cx.tokens[0].clone() };
    cx.run(game, d, &[e]);
    (!d.stopped()).then_some(())
}
