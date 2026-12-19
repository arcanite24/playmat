//! Aminatou, the Fateshifter: "+1: Draw a card, then put a card from your hand on top of your library."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("AminatouTheFateshifter.AminatouPlusEffect", apply)];

/// Draws a card, then chooses a card from hand and puts it on top of the library.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    dredge_or_draw(game, d, you, 1);
    if d.stopped() {
        return None;
    }
    let hand = game.player(you).hand.clone();
    if hand.is_empty() {
        return Some(());
    }
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, you, &hand, &hand, 1, 1, &rule)?;
    if let Some(&card) = chosen.first() {
        if game.obj(card).zone == Zone::Hand {
            to_library(game, card, true);
        }
    }
    Some(())
}
