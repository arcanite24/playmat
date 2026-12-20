//! Scholar of New Horizons: "{T}, Remove a counter from a permanent you control: Search your library for a Plains
//! card and reveal it. If an opponent controls more lands than you, you may put that card onto the battlefield
//! tapped. If you don't put the card onto the battlefield, put it into your hand. Then shuffle."

use super::*;
use crate::card::{Filter, Pred, PutCards};

pub const HANDLERS: &[Handler] = &[Handler::effect("ScholarOfNewHorizons.ScholarOfNewHorizonsEffect", apply)];

/// Searches your library for a Plains card and reveals it; if an opponent controls more lands than you, optionally
/// puts it onto the battlefield tapped, otherwise puts it into your hand, then shuffles.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let filter = Filter(vec![Pred::Type { t: CardType::Land }, Pred::Subtype { s: "Plains".into() }]);
    let chosen = search_library(game, d, you, &filter, 0, 1, src)?;
    if let Some(&card) = chosen.first() {
        let zcc = game.obj(src).zcc;
        game.revealed.push(crate::state::Revealed {
            source: src,
            zcc,
            paren: false,
            cards: vec![(card, Zone::Library)],
        });
        let my_lands = game
            .battlefield
            .iter()
            .filter(|&&o| game.obj(o).controller == you && game.has_type(o, CardType::Land))
            .count();
        let opp_has_more = game.opponents_of(you).into_iter().any(|opp| {
            game.battlefield
                .iter()
                .filter(|&&o| game.obj(o).controller == opp && game.has_type(o, CardType::Land))
                .count()
                > my_lands
        });
        let mut to_bf = false;
        if opp_has_more && choose_use(game, d, you, "Put the card onto the battlfield tapped?")? {
            if !put_cards(game, d, you, &[card], PutCards::BattlefieldTapped) {
                return None;
            }
            to_bf = game.obj(card).zone == Zone::Battlefield;
        }
        if !to_bf {
            game.move_to(card, Zone::Hand);
        }
    }
    let mut library = std::mem::take(&mut game.player_mut(you).library);
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    Some(())
}
