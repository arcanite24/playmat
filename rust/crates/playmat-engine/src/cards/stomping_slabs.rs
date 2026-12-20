//! Stomping Slabs: "Reveal the top seven cards of your library, then put those cards on the bottom of your library
//! in any order. If a card named Stomping Slabs was revealed this way, Stomping Slabs deals 7 damage to any target."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("StompingSlabs.StompingSlabsEffect", apply)];

/// Reveals the top seven cards of the controller's library, puts them on the bottom in any order, and deals 7 damage
/// to the target if a card named Stomping Slabs was revealed.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let cards: Vec<ObjId> = game.player(you).library.iter().take(7).copied().collect();
    if cards.is_empty() {
        return Some(());
    }
    let zcc = game.obj(src).zcc;
    let revealed_cards = cards.iter().map(|&c| (c, Zone::Library)).collect();
    game.revealed.push(crate::state::Revealed { source: src, zcc, paren: false, cards: revealed_cards });
    let found = cards.iter().any(|&c| game.obj(c).name() == "Stomping Slabs");
    if !put_on_library(game, d, you, &cards, false, true) {
        return None;
    }
    if found {
        if let Some(target) = cx.target(0) {
            deal_damage(game, src, target, 7, false);
        }
    }
    Some(())
}
