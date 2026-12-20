//! Oreskos Explorer: "When Oreskos Explorer enters, search your library for up to X Plains cards, where X is the
//! number of players who control more lands than you. Reveal those cards, put them into your hand, then shuffle."

use super::*;
use crate::card::{Filter, Pred};

pub const HANDLERS: &[Handler] = &[Handler::effect("OreskosExplorer.OreskosExplorerEffect", apply)];

/// Counts players controlling more lands than you, searches your library for up to that many Plains cards, reveals
/// them, puts them into your hand, then shuffles your library.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let count_lands = |seat: Seat| {
        game.battlefield
            .iter()
            .filter(|&&p| {
                !game.obj(p).phased_out && game.obj(p).controller == seat && game.has_type(p, CardType::Land)
            })
            .count()
    };
    let my_lands = count_lands(you);
    let mut lands_to_search = 0usize;
    for seat in 0..game.seats() {
        if seat != you && !game.player(seat).lost && count_lands(seat) > my_lands {
            lands_to_search += 1;
        }
    }
    if lands_to_search > 0 {
        let filter = Filter::of(vec![Pred::Type { t: CardType::Land }, Pred::Subtype { s: "Plains".into() }]);
        let found = search_library(game, d, you, &filter, 0, lands_to_search, src)?;
        if !found.is_empty() {
            let zcc = game.obj(src).zcc;
            let cards = found.iter().map(|&c| (c, Zone::Library)).collect();
            game.revealed.push(crate::state::Revealed { source: src, zcc, paren: false, cards });
            for c in found {
                game.move_to(c, Zone::Hand);
            }
        }
    }
    let mut library = std::mem::take(&mut game.player_mut(you).library);
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    Some(())
}
