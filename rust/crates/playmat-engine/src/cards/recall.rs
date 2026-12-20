//! Recall: "Discard X cards, then return a card from your graveyard to your hand for each card discarded this way.
//! Exile Recall."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Recall.RecallEffect", apply)];

/// Discards X cards, then returns that many cards from your graveyard to your hand (not targeted).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let discarded = discard(game, d, you, cx.item.x);
    if d.stopped() {
        return None;
    }
    if discarded.is_empty() {
        return Some(());
    }
    let n = discarded.len();
    let gy = game.player(you).graveyard.clone();
    if gy.is_empty() {
        return Some(());
    }
    let pick_count = n.min(gy.len());
    let chosen = choose_cards(game, d, you, &gy, &gy, pick_count, pick_count, "")?;
    for c in chosen {
        if game.obj(c).zone == Zone::Graveyard {
            game.move_to(c, Zone::Hand);
        }
    }
    Some(())
}
