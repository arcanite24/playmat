//! Ghastlord of Fugue: "Whenever Ghastlord of Fugue deals combat damage to a player, that player reveals their hand.
//! You choose a card from it. That player exiles that card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("GhastlordOfFugue.GhastlordOfFugueEffect", apply)];

/// Reveals the target player's hand, lets you choose a card from it, and exiles that card.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let target_player = cx.player(0)?;
    let hand = game.player(target_player).hand.clone();
    if hand.is_empty() {
        return Some(());
    }
    let src = cx.source_id();
    let zcc = game.obj(src).zcc;
    game.revealed.push(crate::state::Revealed {
        source: src,
        zcc,
        paren: false,
        cards: hand.iter().map(|c| (*c, Zone::Hand)).collect(),
    });
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, you, &hand, &hand, 1, 1, &rule)?;
    if let Some(&card) = chosen.first() {
        if game.obj(card).zone == Zone::Hand {
            game.move_to(card, Zone::Exile);
        }
    }
    Some(())
}
