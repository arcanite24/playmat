//! Tithe: "Search your library for a Plains card. If target opponent controls more lands than you, you may search your
//! library for an additional Plains card. Reveal those cards, put them into your hand, then shuffle."

use super::*;
use crate::card::{CardType, Filter, Pred};

pub const HANDLERS: &[Handler] = &[Handler::effect("Tithe.TitheEffect", apply)];

/// Counts non-phased-out lands controlled by `seat`.
fn count_lands(game: &Game, seat: Seat) -> usize {
    game.battlefield
        .iter()
        .copied()
        .filter(|&id| {
            let o = game.obj(id);
            !o.phased_out && o.controller == seat && game.has_type(id, CardType::Land)
        })
        .count()
}

/// Searches the controller's library for up to 1 Plains card (or up to 2 if target opponent controls more lands),
/// reveals them, puts them into hand, and shuffles.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let your_lands = count_lands(game, you);
    let opp_lands = cx.player(0).map_or(0, |opp| count_lands(game, opp));
    let max = if opp_lands > your_lands { 2 } else { 1 };
    let filter = Filter::of(vec![Pred::Subtype { s: "Plains".into() }]);
    let chosen = search_library(game, d, you, &filter, 0, max, src)?;
    if !chosen.is_empty() {
        let zcc = game.obj(src).zcc;
        let cards = chosen.iter().map(|&c| (c, Zone::Library)).collect();
        game.revealed.push(crate::state::Revealed { source: src, zcc, paren: false, cards });
        for c in chosen {
            game.move_to(c, Zone::Hand);
        }
    }
    let mut library = std::mem::take(&mut game.player_mut(you).library);
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    Some(())
}
