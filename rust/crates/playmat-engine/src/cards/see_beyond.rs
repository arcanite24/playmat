//! See Beyond: "Draw two cards, then shuffle a card from your hand into your library."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SeeBeyond.SeeBeyondEffect", apply)];

/// Draws two cards, then puts a chosen card from hand on top of the library and shuffles.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    draw(game, you, 2);
    let hand = game.player(you).hand.clone();
    if !hand.is_empty() {
        let chosen = choose_cards(game, d, you, &hand, &hand, 1, 1, "card to shuffle into your library")?;
        if let Some(&card) = chosen.first() {
            to_library(game, card, true);
            let mut library = std::mem::take(&mut game.player_mut(you).library);
            game.rng.shuffle(&mut library);
            game.player_mut(you).library = library;
        }
    }
    Some(())
}
