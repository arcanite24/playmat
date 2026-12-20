//! Celebrate the Harvest: "Search your library for up to X basic land cards, where X is the number of different
//! powers among creatures you control. Put those cards onto the battlefield tapped, then shuffle."

use super::*;
use std::collections::HashSet;

pub const HANDLERS: &[Handler] = &[Handler::effect("CelebrateTheHarvest.CelebrateTheHarvestEffect", apply)
    .filters(&["StaticFilters.FILTER_CARD_BASIC_LAND"])];

/// Counts distinct powers among creatures the controller controls, searches their library for up to that many basic
/// land cards, puts them onto the battlefield tapped, and shuffles.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let powers: HashSet<i32> = game
        .battlefield
        .iter()
        .copied()
        .filter(|p| game.obj(*p).controller == you && game.has_type(*p, CardType::Creature))
        .map(|p| game.power_toughness(p).0)
        .collect();
    let chosen = search_library(game, d, you, &cx.filters[0], 0, powers.len(), cx.source_id())?;
    if !chosen.is_empty() && !put_cards(game, d, you, &chosen, crate::card::PutCards::BattlefieldTapped) {
        return None;
    }
    let mut library = game.player(you).library.clone();
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    Some(())
}
