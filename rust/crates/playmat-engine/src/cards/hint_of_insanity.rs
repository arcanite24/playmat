//! Hint of Insanity: "Target player reveals their hand. That player discards all nonland cards with the same name
//! as another card in their hand."

use super::*;
use std::collections::HashMap;

pub const HANDLERS: &[Handler] = &[Handler::effect("HintOfInsanity.HintOfInsanityEffect", apply)];

/// Counts card names across the target player's entire hand (including lands), then discards every nonland card
/// sharing a name with another card in that hand.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0) else {
        return Some(());
    };
    let hand = game.player(player).hand.clone();
    let mut name_counts: HashMap<String, usize> = HashMap::new();
    for &c in &hand {
        *name_counts.entry(game.obj(c).name().to_string()).or_insert(0) += 1;
    }
    let to_discard: Vec<ObjId> = hand
        .into_iter()
        .filter(|&c| {
            !game.has_type(c, CardType::Land)
                && name_counts.get(game.obj(c).name()).copied().unwrap_or(0) > 1
        })
        .collect();
    for card in to_discard {
        discard_card(game, player, card);
    }
    Some(())
}
