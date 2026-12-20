//! Tempt with Discovery: "Tempting offer - Search your library for a land card and put it onto the battlefield. Each
//! opponent may search their library for a land card and put it onto the battlefield. For each opponent who searches
//! a library this way, search your library for a land card and put it onto the battlefield. Then each player who
//! searched a library this way shuffles."

use super::*;
use crate::card::{Filter, Pred, PutCards};

pub const HANDLERS: &[Handler] = &[Handler::effect("TemptWithDiscovery.TemptWithDiscoveryEffect", apply)];

/// Executes Tempt with Discovery's search sequence, tracking every player who searched and shuffling their libraries
/// at the end.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let land_filter = Filter::of(vec![Pred::Type { t: CardType::Land }]);
    let mut players_shuffle = vec![you];

    let found = search_library(game, d, you, &land_filter, 0, 1, src)?;
    if !found.is_empty() && !put_cards(game, d, you, &found, PutCards::Battlefield) {
        return None;
    }

    let mut opponents_used = 0usize;
    for opp in game.opponents_of(you) {
        if choose_use(game, d, opp, "Search your library for a land card and put it onto the battlefield?")? {
            opponents_used += 1;
            players_shuffle.push(opp);
            let opp_found = search_library(game, d, opp, &land_filter, 0, 1, src)?;
            if !opp_found.is_empty() && !put_cards(game, d, opp, &opp_found, PutCards::Battlefield) {
                return None;
            }
        }
    }

    if opponents_used > 0 {
        let extra = search_library(game, d, you, &land_filter, 0, opponents_used, src)?;
        if !extra.is_empty() && !put_cards(game, d, you, &extra, PutCards::Battlefield) {
            return None;
        }
    }

    for p in players_shuffle {
        let mut library = std::mem::take(&mut game.player_mut(p).library);
        game.rng.shuffle(&mut library);
        game.player_mut(p).library = library;
    }
    Some(())
}
