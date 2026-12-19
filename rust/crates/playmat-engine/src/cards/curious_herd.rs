//! Curious Herd: "Choose target opponent. You create X 3/3 green Beast creature tokens, where X is the number of
//! artifacts that player controls."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("CuriousHerd.CuriousHerdEffect", apply).tokens(&["BeastToken"])];

/// Counts artifacts controlled by target opponent and creates that many 3/3 green Beast tokens for the controller.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(opp) = cx.player(0) else { return Some(()) };
    let count = game
        .battlefield
        .iter()
        .filter(|&&p| game.obj(p).controller == opp && game.has_type(p, CardType::Artifact))
        .count() as i32;
    if count > 0 {
        cx.create_tokens(game, d, &cx.tokens[0], count);
    }
    (!d.stopped()).then_some(())
}
