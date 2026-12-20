//! Arachnus Spinner: "Tap an untapped Spider you control: Search your graveyard and/or library for a card named
//! Arachnus Web and put it onto the battlefield attached to target creature. If you search your library this way,
//! shuffle."

use super::*;
use crate::card::{Filter, Pred};

pub const HANDLERS: &[Handler] = &[Handler::effect("ArachnusSpinner.ArachnusSpinnerEffect", apply)];

/// Optionally searches your graveyard for Arachnus Web; if none is chosen there, searches your library for Arachnus
/// Web and shuffles. If a card is found and the target creature is still on the battlefield, puts it onto the
/// battlefield attached to that creature.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let filter = Filter::of(vec![Pred::Name { n: "Arachnus Web".into() }]);
    let mut card: Option<ObjId> = None;

    if choose_use(game, d, you, "Search your graveyard for Arachnus Web?")? {
        let gy = game.player(you).graveyard.clone();
        let matches: Vec<ObjId> =
            gy.iter().copied().filter(|&c| game.filter_matches(&filter, you, Some(src), c)).collect();
        let picked = choose_cards(game, d, you, &gy, &matches, 0, 1, "card named Arachnus Web")?;
        card = picked.first().copied();
    }

    if card.is_none() {
        let picked = search_library(game, d, you, &filter, 0, 1, src)?;
        card = picked.first().copied();
        let mut library = game.player(you).library.clone();
        game.rng.shuffle(&mut library);
        game.player_mut(you).library = library;
    }

    if let Some(web) = card {
        if let Some(target) = cx.obj(0) {
            if game.obj(target).zone == Zone::Battlefield {
                let target_zcc = game.obj(target).zcc;
                game.attach_entering = Some((web, target, target_zcc));
                enter_battlefield(game, d, web, you, false);
                if game.attach_entering.is_some_and(|(a, _, _)| a == web) {
                    game.attach_entering = None;
                }
                if d.stopped() {
                    return None;
                }
            }
        }
    }
    Some(())
}
