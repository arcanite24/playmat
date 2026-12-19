//! Chittering Rats: "When Chittering Rats enters the battlefield, target opponent puts a card from their hand on top
//! of their library."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ChitteringRats.ChitteringRatsEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(opp) = cx.player(0) else {
        return Some(());
    };
    let hand = game.player(opp).hand.clone();
    if hand.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, opp, &hand, &hand, 1, 1, "put on top of your library")?;
    if let Some(&card) = chosen.first() {
        if game.obj(card).zone == Zone::Hand {
            to_library(game, card, true);
        }
    }
    Some(())
}
