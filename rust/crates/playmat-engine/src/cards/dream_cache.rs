//! Dream Cache: "Draw three cards, then put two cards from your hand both on top of your library or both on the bottom
//! of your library."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DreamCache.DreamCacheEffect", apply)];

/// Draws three cards, asks whether to put two cards from hand on top (or bottom), chooses two cards, and puts them
/// there in random order.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    draw(game, you, 3);
    let put_on_top = choose_use(game, d, you, "Put cards on top?")?;
    let hand = game.player(you).hand.clone();
    if hand.len() >= 2 {
        let chosen = choose_cards(game, d, you, &hand, &hand, 2, 2, "card from your hand")?;
        if !chosen.is_empty() && !put_on_library(game, d, you, &chosen, put_on_top, false) {
            return None;
        }
    }
    Some(())
}
