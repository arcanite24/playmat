//! Hired Giant: "When Hired Giant enters, each other player may search their library for a land card and put that
//! card onto the battlefield. Then each player who searched their library this way shuffles."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("HiredGiant.HiredGiantEffect", apply)];

/// Each opponent in turn order may search for a land card and put it onto the battlefield; those who found one shuffle.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let src = cx.source_id();
    let filter = Filter(vec![crate::card::Pred::Type { t: crate::card::CardType::Land }]);
    let mut searched = Vec::new();
    for k in 1..game.seats() {
        let p = (controller + k) % game.seats();
        if game.player(p).lost {
            continue;
        }
        if !choose_use(game, d, p, "Search your library for a land card and put it onto the battlefield?")? {
            continue;
        }
        let found = search_library(game, d, p, &filter, 1, 1, src)?;
        if let Some(&card) = found.first() {
            if game.obj(card).zone == Zone::Library {
                put_onto_battlefield(game, d, card, p);
                if d.stopped() {
                    return None;
                }
                searched.push(p);
            }
        }
    }
    for p in searched {
        let mut library = game.player(p).library.clone();
        game.rng.shuffle(&mut library);
        game.player_mut(p).library = library;
    }
    Some(())
}
