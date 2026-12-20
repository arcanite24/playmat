//! `ShuffleHandIntoLibraryDrawThatManySourceEffect`: "Shuffle the cards from your hand into your library, then draw
//! that many cards." (Whirlpool Drake, Whirlpool Rider, Whirlpool Warrior).

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("ShuffleHandIntoLibraryDrawThatManySourceEffect", apply),
];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let hand = game.player(you).hand.clone();
    let count = hand.len();
    if count > 0 {
        for card in hand {
            to_library(game, card, true);
        }
        let mut library = game.player(you).library.clone();
        game.rng.shuffle(&mut library);
        game.player_mut(you).library = library;
        draw(game, you, count);
    }
    Some(())
}
