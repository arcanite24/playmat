//! Collected Conjuring: "Exile the top six cards of your library. You may cast up to two sorcery spells with mana
//! value 3 or less from among them without paying their mana costs. Put the exiled cards not cast this way on the
//! bottom of your library in a random order."

use super::*;
use crate::card::{Cmp, Filter, Pred};

pub const HANDLERS: &[Handler] = &[Handler::effect("CollectedConjuring.CollectedConjuringEffect", apply)];

/// Exiles the top six cards of the controller's library, offers to cast up to two sorcery spells with mana value 3 or
/// less for free from among them, and puts the remaining exiled cards on the bottom of the library in random order.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let mut cards: Vec<ObjId> = game.player(controller).library.iter().copied().take(6).collect();
    for &c in &cards {
        game.move_to(c, Zone::Exile);
    }
    cards.retain(|&c| game.obj(c).zone == Zone::Exile);
    let filter = Filter(vec![Pred::Type { t: CardType::Sorcery }, Pred::Mv { cmp: Cmp::FewerThan, n: 4 }]);
    for _ in 0..2 {
        let before = cards.len();
        if !cast_one_for_free_from(game, d, controller, cx.source_id(), &filter, &cards) {
            return None;
        }
        cards.retain(|&c| game.obj(c).zone == Zone::Exile);
        if cards.len() == before {
            break;
        }
    }
    if !put_on_library(game, d, controller, &cards, false, false) {
        return None;
    }
    Some(())
}
