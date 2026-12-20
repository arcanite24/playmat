//! Congregation at Dawn: "Search your library for up to three creature cards and reveal them. Shuffle your library,
//! then put those cards on top of it in any order."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CongregationAtDawn.CongregationAtDawnEffect", apply)
    .filters(&["StaticFilters.FILTER_CARD_CREATURES"])];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut remaining = search_library(game, d, you, &cx.filters[0], 0, 3, cx.source_id())?;
    if remaining.is_empty() {
        return Some(());
    }
    let zcc = game.obj(cx.source_id()).zcc;
    let shown = remaining.iter().map(|c| (*c, Zone::Library)).collect();
    game.revealed.push(crate::state::Revealed { source: cx.source_id(), zcc, paren: false, cards: shown });
    let mut library = game.player(you).library.clone();
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    while remaining.len() > 1 {
        game.set_card_prompt("card to put on your library (last chosen will be on top)", &remaining);
        let picked = loop {
            match ask(game, d, you, &Query::Cards { objs: remaining.clone(), required: true }) {
                Answer::Obj(o) if remaining.contains(&o) => break o,
                Answer::Stop => {
                    game.card_prompt = None;
                    return None;
                }
                _ if d.stopped() => {
                    game.card_prompt = None;
                    return None;
                }
                _ => {}
            }
        };
        game.card_prompt = None;
        remaining.retain(|&c| c != picked);
        to_library(game, picked, true);
    }
    if let Some(&last) = remaining.first() {
        to_library(game, last, true);
    }
    Some(())
}
