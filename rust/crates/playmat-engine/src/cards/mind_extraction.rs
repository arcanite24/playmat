//! Mind Extraction: "As an additional cost to cast this spell, sacrifice a creature. Target player reveals their
//! hand and discards all cards of each of the sacrificed creature's colors."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MindExtraction.MindExtractionEffect", apply)];

/// Reveals target player's hand and makes them discard every card sharing a color with the sacrificed creature.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(p) = cx.player(0) else { return Some(()) };
    let Some(sac) = cx.item.sacrificed.first().copied() else { return Some(()) };
    let sac_colors = game
        .obj(sac)
        .lki_def
        .as_ref()
        .map_or_else(|| game.colors(sac), |d| d.colors.clone());
    let hand = game.player(p).hand.clone();
    if hand.is_empty() {
        return Some(());
    }
    let (src, zcc) = cx.source;
    let cards = hand.iter().copied().map(|c| (c, Zone::Hand)).collect();
    game.revealed.push(crate::state::Revealed { source: src, zcc, paren: false, cards });
    if sac_colors.is_empty() {
        return Some(());
    }
    let to_discard: Vec<ObjId> = hand
        .into_iter()
        .filter(|&c| game.colors(c).iter().any(|col| sac_colors.contains(col)))
        .collect();
    if !to_discard.is_empty() {
        for c in to_discard {
            discard_card(game, p, c);
        }
        game.discarded_cards();
    }
    Some(())
}
