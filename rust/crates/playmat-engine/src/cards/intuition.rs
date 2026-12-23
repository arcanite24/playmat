//! Intuition: "Search your library for three cards and reveal them. Target opponent chooses one. Put that card
//! into your hand and the rest into your graveyard. Then shuffle."

use super::*;
use crate::card::Filter;

pub const HANDLERS: &[Handler] = &[Handler::effect("Intuition.IntuitionEffect", apply)];

fn shuffle_library(game: &mut Game, seat: Seat) {
    let mut library = game.player(seat).library.clone();
    game.rng.shuffle(&mut library);
    game.player_mut(seat).library = library;
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opp) = cx.player(0) else { return Some(()) };
    let src = cx.source_id();
    if game.player(you).library.len() >= 3 && !cant_search_library(game, you, you, src) {
        let filter = Filter::of(Vec::new());
        let found = search_library(game, d, you, &filter, 3, 3, src)?;
        if found.len() == 3 {
            if log::kept(game) {
                let names: Vec<String> = found.iter().map(|&c| log::object(game, c)).collect();
                log::inform(game, format!("{} reveals {}", log::player(you), names.join(", ")));
            }
            let picked = choose_cards(
                game,
                d,
                opp,
                &found,
                &found,
                1,
                1,
                "Choose a card to put into its owner's hand",
            )?;
            let keep = picked.first().copied();
            for c in found {
                if Some(c) == keep {
                    game.move_to(c, Zone::Hand);
                } else {
                    game.move_to(c, Zone::Graveyard);
                }
            }
        }
    }
    shuffle_library(game, you);
    Some(())
}
