//! Enduring Ideal: "Search your library for an enchantment card, put it onto the battlefield, then shuffle."

use super::*;
use crate::card::{Filter, Pred, PutCards};

pub const HANDLERS: &[Handler] = &[Handler::effect("EnduringIdeal.EnduringIdealEffect", apply)];

/// Searches the controller's library for an enchantment card, puts it onto the battlefield, and shuffles if found.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let filter = Filter(vec![Pred::Type { t: CardType::Enchantment }]);
    let found = search_library(game, d, you, &filter, 1, 1, cx.source_id())?;
    if let Some(card) = found.first().copied() {
        if !put_cards(game, d, you, &[card], PutCards::Battlefield) {
            return None;
        }
        let mut library = std::mem::take(&mut game.player_mut(you).library);
        game.rng.shuffle(&mut library);
        game.player_mut(you).library = library;
    }
    Some(())
}
