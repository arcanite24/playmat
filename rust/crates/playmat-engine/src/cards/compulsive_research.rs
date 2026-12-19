//! Compulsive Research: "Target player draws three cards. Then that player discards two cards unless they discard a land
//! card."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("CompulsiveResearch.CompulsiveResearchDiscardEffect", apply)];

/// Has the target player discard a land card if they have one and choose to; otherwise discards two cards.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target_player) = cx.player(0) else { return Some(()) };
    let hand = game.player(target_player).hand.clone();
    if hand.is_empty() {
        return Some(());
    }
    let lands: Vec<ObjId> = hand.iter().copied().filter(|&c| game.has_type(c, CardType::Land)).collect();
    if lands.is_empty() || !choose_use(game, d, target_player, "Discard a land card?")? {
        discard(game, d, target_player, 2);
        return if d.stopped() { None } else { Some(()) };
    }
    let chosen = choose_cards(game, d, target_player, &hand, &lands, 1, 1, "discard a land card")?;
    if let Some(&card) = chosen.first() {
        if game.obj(card).zone == Zone::Hand {
            discard_card(game, target_player, card);
            game.discarded_cards();
            return Some(());
        }
    }
    discard(game, d, target_player, 2);
    if d.stopped() {
        return None;
    }
    Some(())
}
