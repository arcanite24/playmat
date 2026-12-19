//! Surveyor's Scope: "{T}, Exile this artifact: Search your library for up to X basic land cards, where X is the
//! number of players who control at least two more lands than you. Put those cards onto the battlefield, then shuffle."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SurveyorsScope.SurveyorsScopeEffect", apply)
    .filters(&["StaticFilters.FILTER_CARD_BASIC_LAND"])];

/// Searches for up to X basic land cards (where X counts other players with at least two more lands than you), puts
/// them onto the battlefield, then shuffles.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let own_lands = game
        .battlefield
        .iter()
        .filter(|&&id| game.obj(id).controller == you && game.has_type(id, CardType::Land))
        .count();
    let mut x = 0usize;
    let n = game.seats();
    for offset in 1..n {
        let p = (you + offset) % n;
        if game.player(p).lost {
            continue;
        }
        let their_lands = game
            .battlefield
            .iter()
            .filter(|&&id| game.obj(id).controller == p && game.has_type(id, CardType::Land))
            .count();
        if their_lands > own_lands + 1 {
            x += 1;
        }
    }
    if log::kept(game) {
        log::inform(game, format!("Surveyor's Scope: X = {x}"));
    }
    if x >= 1 {
        let chosen = search_library(game, d, you, &cx.filters[0], 0, x, cx.source_id())?;
        for c in chosen {
            put_onto_battlefield(game, d, c, you);
        }
    }
    let mut library = std::mem::take(&mut game.player_mut(you).library);
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    Some(())
}
