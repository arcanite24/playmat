//! Extract Brain: "Target opponent chooses X cards from their hand. Look at those cards. You may cast a spell from
//! among them without paying its mana cost."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ExtractBrain.ExtractBrainEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let Some(opponent) = cx.player(0) else { return Some(()) };
    let x = cx.item.x;
    let hand = game.player(opponent).hand.clone();
    if hand.is_empty() || x < 1 {
        return Some(());
    }
    let min = hand.len().min(x as usize);
    let chosen = choose_cards(game, d, opponent, &hand, &hand, min, usize::MAX, "")?;
    if !cast_one_for_free_from(game, d, controller, cx.source_id(), &Filter::default(), &chosen) {
        return None;
    }
    Some(())
}
