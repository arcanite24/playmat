//! Vendilion Clique: "When Vendilion Clique enters the battlefield, look at target player's hand. You may choose a
//! nonland card from it. If you do, that player reveals the chosen card, puts it on the bottom of their library,
//! then draws a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("VendilionClique.VendilionCliqueEffect", apply)];

/// Lets the controller choose up to one nonland card from the target player's hand; if chosen, reveals it, puts it
/// on the bottom of that player's library, and has that player draw a card.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target_player) = cx.player(0) else { return Some(()) };
    let hand = game.player(target_player).hand.clone();
    if hand.is_empty() {
        return Some(());
    }
    let nonland: Vec<ObjId> = hand.iter().copied().filter(|&c| !game.obj(c).is(CardType::Land)).collect();
    let chosen = choose_cards(game, d, you, &hand, &nonland, 0, 1, "nonland card")?;
    let Some(&card) = chosen.first() else { return Some(()) };
    let src = cx.source_id();
    let zcc = game.obj(src).zcc;
    game.revealed.push(crate::state::Revealed {
        source: src,
        zcc,
        paren: false,
        cards: vec![(card, Zone::Hand)],
    });
    if !put_on_library(game, d, target_player, &[card], false, true) {
        return None;
    }
    draw(game, target_player, 1);
    Some(())
}
