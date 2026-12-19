//! Boundless Realms: "Search your library for up to X basic land cards, where X is the number of lands you control,
//! put them onto the battlefield tapped, then shuffle."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BoundlessRealms.BoundlessRealmsEffect", apply)
    .filters(&["StaticFilters.FILTER_CARD_BASIC_LAND"])];

/// Searches for up to the number of lands the controller controls, puts them onto the battlefield tapped, and shuffles.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(filter) = cx.filters.first() else { return Some(()) };
    let you = cx.controller();
    let amount =
        game.battlefield.iter().filter(|p| game.obj(**p).controller == you && game.has_type(**p, CardType::Land)).count();
    if amount > 0 {
        let chosen = search_library(game, d, you, filter, 0, amount, cx.source_id())?;
        if !chosen.is_empty() && !put_cards(game, d, you, &chosen, crate::card::PutCards::BattlefieldTapped) {
            return None;
        }
    }
    let mut library = game.player(you).library.clone();
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    Some(())
}
