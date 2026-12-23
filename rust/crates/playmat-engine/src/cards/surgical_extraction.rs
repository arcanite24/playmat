//! Surgical Extraction: "Choose target card in a graveyard other than a basic land card. Search its owner's
//! graveyard, hand, and library for any number of cards with the same name as that card and exile them. Then that
//! player shuffles."

use super::*;
use crate::card::{Filter, Pred};

pub const HANDLERS: &[Handler] = &[Handler::effect("SurgicalExtraction.SurgicalExtractionEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target) = cx.obj(0) else { return Some(()) };
    let owner = game.obj(target).owner;
    let name = game.obj(target).name().to_string();
    if name.is_empty() {
        return Some(());
    }

    // Search owner's graveyard
    let gy_all = game.player(owner).graveyard.clone();
    let gy_match: Vec<ObjId> = gy_all.iter().copied().filter(|&c| game.obj(c).name() == name).collect();
    if !gy_match.is_empty() {
        let picked = choose_cards(
            game,
            d,
            you,
            &gy_all,
            &gy_match,
            0,
            gy_match.len(),
            "any number of cards with the same name from graveyard",
        )?;
        for c in picked {
            if game.obj(c).zone == Zone::Graveyard {
                game.move_to(c, Zone::Exile);
            }
        }
    }

    // Search owner's hand
    let hand_all = game.player(owner).hand.clone();
    let hand_match: Vec<ObjId> = hand_all.iter().copied().filter(|&c| game.obj(c).name() == name).collect();
    if !hand_match.is_empty() {
        let picked = choose_cards(
            game,
            d,
            you,
            &hand_all,
            &hand_match,
            0,
            hand_match.len(),
            "any number of cards with the same name from hand",
        )?;
        for c in picked {
            if game.obj(c).zone == Zone::Hand {
                game.move_to(c, Zone::Exile);
            }
        }
    }

    // Search owner's library (respecting search restrictions)
    if !crate::rules::cards::cant_search_library(game, you, owner, cx.source_id()) {
        let lib_filter = Filter::of(vec![Pred::Name { n: name }]);
        let lib_all = game.player(owner).library.clone();
        let lib_match: Vec<ObjId> = lib_all
            .iter()
            .copied()
            .filter(|&c| game.filter_matches(&lib_filter, you, Some(cx.source_id()), c))
            .collect();
        if !lib_match.is_empty() {
            let picked = choose_cards(
                game,
                d,
                you,
                &lib_all,
                &lib_match,
                0,
                lib_match.len(),
                "any number of cards with the same name from library",
            )?;
            for c in picked {
                if game.obj(c).zone == Zone::Library {
                    game.move_to(c, Zone::Exile);
                }
            }
        }
    }

    let mut library = std::mem::take(&mut game.player_mut(owner).library);
    game.rng.shuffle(&mut library);
    game.player_mut(owner).library = library;
    Some(())
}
