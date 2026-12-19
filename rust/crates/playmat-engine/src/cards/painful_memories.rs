//! Painful Memories: "Look at target opponent's hand and choose a card from it. Put that card on top of that player's
//! library."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PainfulMemories.PainfulMemoriesEffect", apply)];

/// Reveals the target opponent's hand, lets the controller choose a card from it, and puts that card on top of its
/// owner's library.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target_player) = cx.player(0) else { return Some(()) };
    let (src, zcc) = cx.source;
    let hand = game.player(target_player).hand.clone();
    if !hand.is_empty() {
        let revealed: Vec<(ObjId, Zone)> = hand.iter().copied().map(|c| (c, Zone::Hand)).collect();
        game.revealed.push(crate::state::Revealed {
            source: src,
            zcc,
            paren: false,
            cards: revealed,
        });
        let picked = choose_cards(game, d, you, &hand, &hand, 1, 1, &item_rule(game, cx.item))?;
        if let Some(&card) = picked.first() {
            to_library(game, card, true);
        }
    }
    Some(())
}
