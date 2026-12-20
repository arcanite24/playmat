//! Sword of Hearth and Home: "Whenever equipped creature deals combat damage to a player, exile up to one target
//! creature you own, then search your library for a basic land card. Put both cards onto the battlefield under your
//! control, then shuffle."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SwordOfHearthAndHome.SwordOfHearthAndHomeEffect", apply)
    .filters(&["StaticFilters.FILTER_CARD_BASIC_LAND"])];

/// Exiles the targeted creature you own (if any), searches for a basic land card, puts both cards onto the battlefield
/// under your control, then shuffles.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut cards = Vec::new();
    if let Some(perm) = cx.obj(0) {
        if game.obj(perm).zone == Zone::Battlefield {
            game.move_to(perm, Zone::Exile);
            if game.obj(perm).zone == Zone::Exile && !game.obj(perm).token {
                cards.push(perm);
            }
        }
    }
    let chosen = search_library(game, d, you, &cx.filters[0], 1, 1, cx.source_id())?;
    cards.extend(chosen);
    for c in cards {
        put_onto_battlefield(game, d, c, you);
    }
    let mut library = std::mem::take(&mut game.player_mut(you).library);
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    Some(())
}
