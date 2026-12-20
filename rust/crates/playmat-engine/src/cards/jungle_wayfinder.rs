//! Jungle Wayfinder: "When Jungle Wayfinder enters, each player may search their library for a basic land card,
//! reveal it, put it into their hand, then shuffle."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("JungleWayfinder.JungleWayfinderEffect", apply)
    .filters(&["StaticFilters.FILTER_CARD_BASIC_LAND"])];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let n = game.seats();
    let players: Vec<Seat> = (0..n).map(|i| (you + i) % n).filter(|&p| !game.player(p).lost).collect();
    for p in players {
        if choose_use(game, d, p, "Search your library for a card to put into your hand?")? {
            let chosen = search_library(game, d, p, &cx.filters[0], 0, 1, cx.source_id())?;
            for card in chosen {
                if game.obj(card).zone == Zone::Library {
                    let zone = game.obj(card).zone;
                    game.revealed.push(crate::state::Revealed {
                        source: cx.source_id(),
                        zcc: cx.source.1,
                        paren: false,
                        cards: vec![(card, zone)],
                    });
                    game.move_to(card, Zone::Hand);
                }
            }
            let mut library = game.player(p).library.clone();
            game.rng.shuffle(&mut library);
            game.player_mut(p).library = library;
        }
    }
    Some(())
}
