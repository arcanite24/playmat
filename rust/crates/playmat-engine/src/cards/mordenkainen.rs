//! Mordenkainen:
//! - "+2: Draw two cards, then put a card from your hand on the bottom of your library."
//! - "-2: Create a blue Dog Illusion creature token with 'This creature's power and toughness are each equal to twice
//!   the number of cards in your hand.'"
//! - "-10: Exchange your hand and library, then shuffle. You get an emblem with 'You have no maximum hand size.'"

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("Mordenkainen.MordenkainenDrawEffect", draw_and_bottom),
    Handler::effect("Mordenkainen.MordenkainenExchangeEffect", exchange_hand_library),
    Handler::value("DogIllusionToken.DogIllusionValue", dog_illusion_value),
];

/// Draw two cards, then choose a card from your hand and put it on the bottom of your library.
fn draw_and_bottom(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    dredge_or_draw(game, d, you, 2);
    if d.stopped() {
        return None;
    }
    let hand = game.player(you).hand.clone();
    if hand.is_empty() {
        return Some(());
    }
    let picked = choose_cards(game, d, you, &hand, &hand, 1, 1, "card in your hand")?;
    if let Some(&card) = picked.first() {
        to_library(game, card, false);
    }
    Some(())
}

/// Exchange your hand and library, then shuffle your library.
fn exchange_hand_library(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let hand: Vec<ObjId> = game.player(you).hand.clone();
    let library: Vec<ObjId> = game.player(you).library.clone();
    for c in hand {
        to_library(game, c, true);
    }
    for c in library {
        game.move_to(c, Zone::Hand);
    }
    let mut new_lib = game.player(you).library.clone();
    game.rng.shuffle(&mut new_lib);
    game.player_mut(you).library = new_lib;
    Some(())
}

/// `DogIllusionValue`: twice the number of cards in your hand.
fn dog_illusion_value(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    (game.player(you).hand.len() as i32) * 2
}
