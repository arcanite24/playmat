//! Goblin Engineer: "When Goblin Engineer enters the battlefield, you may search your library for an artifact card,
//! put it into your graveyard, then shuffle."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("GoblinEngineer.GoblinEngineerEffect", apply)
    .filters(&["StaticFilters.FILTER_CARD_ARTIFACT_AN"])];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let filter = &cx.filters[0];
    let chosen = search_library(game, d, you, filter, 0, 1, cx.source_id())?;
    if let Some(&card) = chosen.first() {
        game.move_to(card, Zone::Graveyard);
    }
    let mut library = std::mem::take(&mut game.player_mut(you).library);
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    Some(())
}
