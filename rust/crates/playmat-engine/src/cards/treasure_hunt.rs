//! Treasure Hunt: "Reveal cards from the top of your library until you reveal a nonland card, then put all cards
//! revealed this way into your hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TreasureHunt.TreasureHuntEffect", apply)];

/// Reveals cards from the top of the controller's library until a nonland card is revealed, then moves all revealed
/// cards into the controller's hand.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    if game.player(you).library.is_empty() {
        return Some(());
    }
    let mut revealed = Vec::new();
    for card in game.player(you).library.iter().copied() {
        revealed.push(card);
        if !game.has_type(card, CardType::Land) {
            break;
        }
    }
    let src = cx.source_id();
    let cur_zcc = game.obj(src).zcc;
    game.revealed.push(crate::state::Revealed {
        source: src,
        zcc: cur_zcc,
        paren: false,
        cards: revealed.iter().map(|&c| (c, Zone::Library)).collect(),
    });
    for card in revealed {
        if game.obj(card).zone == Zone::Library {
            game.move_to(card, Zone::Hand);
        }
    }
    Some(())
}
