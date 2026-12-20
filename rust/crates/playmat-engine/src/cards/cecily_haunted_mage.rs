//! Cecily, Haunted Mage: "Your maximum hand size is eleven. Whenever Cecily, Haunted Mage attacks, you draw a card
//! and you lose 1 life. Then if you have eleven or more cards in your hand, you may cast an instant or sorcery spell
//! from your hand without paying its mana cost. Friends forever"

use super::*;
use crate::card::Pred;

pub const HANDLERS: &[Handler] = &[Handler::effect("CecilyHauntedMage.CecilyHauntedMageEffect", apply)];

/// Draws a card and loses 1 life; if the controller then has 11 or more cards in hand, may cast an instant or
/// sorcery card from hand without paying its mana cost.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    draw(game, you, 1);
    lose_life(game, you, 1);
    let hand = game.player(you).hand.clone();
    if hand.len() < 11 {
        return Some(());
    }
    let filter = Filter(vec![Pred::Or {
        xs: vec![Pred::Type { t: CardType::Instant }, Pred::Type { t: CardType::Sorcery }],
    }]);
    if !cast_one_for_free_from(game, d, you, cx.source_id(), &filter, &hand) {
        return None;
    }
    Some(())
}
