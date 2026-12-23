//! Unmarked Grave: "Search your library for a nonlegendary card, put that card into your graveyard, then shuffle."

use super::*;
use crate::card::{Filter, Pred};

pub const HANDLERS: &[Handler] = &[Handler::effect("UnmarkedGrave.UnmarkedGraveEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let filter = Filter(vec![Pred::Not { x: Box::new(Pred::Supertype { s: "LEGENDARY".into() }) }]);
    let found = search_library(game, d, you, &filter, 0, 1, cx.source_id())?;
    for card in found {
        if game.obj(card).zone == Zone::Library {
            game.move_to(card, Zone::Graveyard);
        }
    }
    let mut lib = game.player(you).library.clone();
    game.rng.shuffle(&mut lib);
    game.player_mut(you).library = lib;
    Some(())
}
