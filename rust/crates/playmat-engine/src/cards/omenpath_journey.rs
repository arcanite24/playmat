//! Omenpath Journey:
//! "When Omenpath Journey enters the battlefield, search your library for up to five land cards that have different
//! names, exile them, then shuffle.
//! At the beginning of your end step, choose a card at random exiled with Omenpath Journey and put it onto the
//! battlefield tapped."

use super::*;
use crate::card::{Filter, Pred};

pub const HANDLERS: &[Handler] = &[
    Handler::effect("OmenpathJourney.OmenpathJourneySearchEffect", search_effect),
    Handler::effect("OmenpathJourney.OmenpathJourneyChooseEffect", choose_effect),
];

/// Searches the controller's library for up to five land cards with different names, exiles them linked to this
/// source, then shuffles the library.
fn search_effect(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let filter = Filter::of(vec![Pred::Type { t: CardType::Land }, Pred::DifferentName]);
    let chosen = search_library(game, d, you, &filter, 0, 5, cx.source_id())?;
    for card in chosen {
        game.move_to(card, Zone::Exile);
        if game.obj(card).zone == Zone::Exile {
            game.obj_mut(card).exiled_with = Some(cx.source);
        }
    }
    let mut library = game.player(you).library.clone();
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    Some(())
}

/// Chooses a card at random exiled with this source and puts it onto the battlefield tapped.
fn choose_effect(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let exiled: Vec<ObjId> =
        game.exile.iter().copied().filter(|&c| game.obj(c).exiled_with == Some(cx.source)).collect();
    if exiled.is_empty() {
        return Some(());
    }
    let i = if exiled.len() < 2 { 0 } else { game.rng.next_int_bound(exiled.len() as i32) as usize };
    let card = exiled[i];
    if !put_cards(game, d, you, &[card], crate::card::PutCards::BattlefieldTapped) {
        return None;
    }
    Some(())
}
