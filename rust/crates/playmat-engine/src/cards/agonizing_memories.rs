//! Agonizing Memories: "Look at target player's hand and choose two cards from it. Put them on top of that player's
//! library in any order."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("AgonizingMemories.AgonizingMemoriesEffect", apply)];

/// Twice, if the target player's hand isn't empty, choose a card from it and put it on top of their library
/// (the last chosen card ends up on top).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target_player) = cx.player(0) else { return Some(()) };
    let initial_hand = game.player(target_player).hand.clone();
    if !initial_hand.is_empty() {
        let zcc = game.obj(cx.source_id()).zcc;
        game.looked_at.push(crate::state::LookedAt {
            viewer: you,
            source: cx.source_id(),
            zcc,
            bare: false,
            cards: initial_hand,
        });
    }
    let rule = "card to put on the top of library (last chosen will be on top)";
    for _ in 0..2 {
        let hand = game.player(target_player).hand.clone();
        if hand.is_empty() {
            break;
        }
        let chosen = choose_cards(game, d, you, &hand, &hand, 1, 1, rule)?;
        if let Some(&card) = chosen.first() {
            to_library(game, card, true);
        }
    }
    Some(())
}
