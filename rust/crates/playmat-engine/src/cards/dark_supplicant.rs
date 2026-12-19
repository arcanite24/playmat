//! Dark Supplicant: "{T}, Sacrifice three Clerics: Search your graveyard, hand, and/or library for a card named Scion
//! of Darkness and put it onto the battlefield. If you search your library this way, shuffle."

use super::*;
use crate::card::{Filter, Pred};

pub const HANDLERS: &[Handler] = &[Handler::effect("DarkSupplicant.DarkSupplicantEffect", apply)];

/// Lets the controller search their graveyard, hand, and/or library in order for a card named Scion of Darkness, puts
/// it onto the battlefield, and shuffles if the library was searched.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut selected: Option<ObjId> = None;

    if choose_use(game, d, you, "Search your graveyard for Scion of Darkness?")? {
        let grave = game.player(you).graveyard.clone();
        let possible: Vec<ObjId> = grave.iter().copied().filter(|&c| game.obj(c).name() == "Scion of Darkness").collect();
        if !possible.is_empty() {
            let chosen = choose_cards(game, d, you, &grave, &possible, 1, 1, "")?;
            selected = chosen.first().copied();
        }
    }

    if selected.is_none() && choose_use(game, d, you, "Search your hand for Scion of Darkness?")? {
        let hand = game.player(you).hand.clone();
        let possible: Vec<ObjId> = hand.iter().copied().filter(|&c| game.obj(c).name() == "Scion of Darkness").collect();
        if !hand.is_empty() {
            let chosen = choose_cards(game, d, you, &hand, &possible, 0, 1, "")?;
            selected = chosen.first().copied();
        }
    }

    let mut library_searched = false;
    if selected.is_none() && choose_use(game, d, you, "Search your library for Scion of Darkness?")? {
        library_searched = true;
        let filter = Filter::of(vec![Pred::Name { n: "Scion of Darkness".into() }]);
        let found = search_library(game, d, you, &filter, 0, 1, cx.source_id())?;
        selected = found.first().copied();
    }

    if let Some(card) = selected {
        put_onto_battlefield(game, d, card, you);
    }
    if library_searched {
        let mut library = game.player(you).library.clone();
        game.rng.shuffle(&mut library);
        game.player_mut(you).library = library;
    }
    Some(())
}
