//! Infernal Tutor: "Reveal a card from your hand. Search your library for a card with the same name as that card,
//! reveal it, put it into your hand, then shuffle. Hellbent - If you have no cards in hand, instead search your
//! library for a card, put it into your hand, then shuffle."

use super::*;
use crate::card::{Filter, Pred};

pub const HANDLERS: &[Handler] = &[Handler::effect("InfernalTutor.InfernalTutorEffect", apply)];

/// Reveals a card from the controller's hand (auto-picking if only one), searches the library for a card with the
/// same name, reveals it, puts it into hand, and shuffles.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let ctrl = cx.controller();
    let src = cx.source_id();
    let hand = game.player(ctrl).hand.clone();
    if hand.is_empty() {
        return Some(());
    }
    let revealed_card = if hand.len() > 1 {
        let rule = item_rule(game, cx.item);
        choose_cards(game, d, ctrl, &hand, &hand, 1, 1, &rule)?.first().copied()
    } else {
        hand.first().copied()
    };
    let filter = if let Some(card) = revealed_card {
        game.revealed.push(crate::state::Revealed {
            source: src,
            zcc: cx.source.1,
            paren: false,
            cards: vec![(card, Zone::Hand)],
        });
        let name = game.obj(card).name().to_string();
        Filter(vec![Pred::Name { n: name }])
    } else {
        Filter::default()
    };
    if cards::cant_search_library(game, ctrl, ctrl, src) {
        return Some(());
    }
    let chosen = search_library(game, d, ctrl, &filter, 1, 1, src)?;
    if let Some(&found) = chosen.first() {
        if game.obj(found).zone == Zone::Library {
            game.revealed.push(crate::state::Revealed {
                source: src,
                zcc: cx.source.1,
                paren: false,
                cards: vec![(found, Zone::Library)],
            });
            game.move_to(found, Zone::Hand);
        }
    }
    if game.player(ctrl).library.len() >= 2 {
        let mut lib = std::mem::take(&mut game.player_mut(ctrl).library);
        game.rng.shuffle(&mut lib);
        game.player_mut(ctrl).library = lib;
    }
    Some(())
}
