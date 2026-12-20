//! Credit Voucher: "{2}, {T}, Sacrifice Credit Voucher: Shuffle any number of cards from your hand into your library,
//! then draw that many cards."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CreditVoucher.CreditVoucherEffect", apply)];

/// Chooses any number of cards from hand, moves them to library, shuffles, then draws that many cards.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let hand = game.player(you).hand.clone();
    if hand.is_empty() {
        let mut library = game.player(you).library.clone();
        game.rng.shuffle(&mut library);
        game.player_mut(you).library = library;
        return Some(());
    }
    let chosen = choose_cards_rounds_rule(game, d, you, &hand, 0, hand.len(), "card in your hand to shuffle away")?;
    let mut shuffled = 0;
    for c in chosen {
        if game.obj(c).zone == Zone::Hand {
            to_library(game, c, true);
            shuffled += 1;
        }
    }
    let mut library = game.player(you).library.clone();
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    if shuffled > 0 {
        draw(game, you, shuffled);
    }
    Some(())
}
