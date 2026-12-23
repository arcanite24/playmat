//! Corpse Connoisseur: "When Corpse Connoisseur enters, you may search your library for a creature card, put it
//! into your graveyard, then shuffle."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CorpseConnoisseur.SearchLibraryPutInGraveyard", apply)
    .filters(&["StaticFilters.FILTER_CARD_CREATURE"])];

/// Searches the controller's library for a creature card, puts it into their graveyard, and shuffles.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(filter) = cx.filters.first() else { return Some(()) };
    let found = search_library(game, d, you, filter, 0, 1, cx.source_id())?;
    if let Some(&card) = found.first() {
        if game.obj(card).zone == Zone::Library {
            game.move_to(card, Zone::Graveyard);
        }
    }
    let mut lib = game.player(you).library.clone();
    game.rng.shuffle(&mut lib);
    game.player_mut(you).library = lib;
    Some(())
}
