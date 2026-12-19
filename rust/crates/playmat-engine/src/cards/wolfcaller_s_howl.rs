//! Wolfcaller's Howl: "At the beginning of your upkeep, create X 2/2 green Wolf creature tokens, where X is the number
//! of your opponents with four or more cards in hand."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("WolfcallersHowl.WolfcallersHowlEffect", apply).tokens(&["WolfToken"])];

/// Counts opponents with four or more cards in hand and creates that many 2/2 green Wolf creature tokens.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let count = (1..game.seats())
        .map(|i| (you + i) % game.seats())
        .filter(|&opp| !game.player(opp).lost && game.player(opp).hand.len() >= 4)
        .count();
    if count > 0 {
        if let Some(token) = cx.tokens.first() {
            cx.create_tokens(game, d, token, count as i32);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
