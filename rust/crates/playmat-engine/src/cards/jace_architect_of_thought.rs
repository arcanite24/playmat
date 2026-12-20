//! Jace, Architect of Thought (-8): "For each player, search that player's library for a nonland card and exile it,
//! then that player shuffles. You may cast those cards without paying their mana costs."

use super::*;
use crate::card::{Filter, Pred};

pub const HANDLERS: &[Handler] = &[Handler::effect("JaceArchitectOfThought.JaceArchitectOfThoughtEffect3", apply)];

/// Optionally logs looking at all libraries, searches each player's library for a nonland card to exile (shuffling
/// when a card is exiled), then offers to cast the exiled cards without paying their mana costs.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    if choose_use(game, d, you, "Look at all players' libraries before card select?")? {
        log::inform(game, format!("{} is looking at all players' libraries.", log::player(you)));
    }
    let filter = Filter(vec![Pred::Not { x: Box::new(Pred::Type { t: CardType::Land }) }]);
    let mut exiled: Vec<ObjId> = Vec::new();
    for i in 0..game.seats() {
        let p = (you + i) % game.seats();
        if game.player(p).lost {
            continue;
        }
        let found = search_other_library(game, d, you, p, &filter, src)?;
        let Some(card) = found else {
            continue;
        };
        exiled.push(card);
        game.move_to(card, Zone::Exile);
        if game.player(p).library.len() >= 2 {
            let mut library = std::mem::take(&mut game.player_mut(p).library);
            game.rng.shuffle(&mut library);
            game.player_mut(p).library = library;
        }
    }
    exiled.retain(|&c| game.obj(c).zone == Zone::Exile);
    super::etali_primal_storm::cast_multiple_for_free(game, d, cx, you, exiled)
}

/// Searches `owner`'s library on behalf of `searcher` for up to one card matching `filter`.
fn search_other_library(
    game: &mut Game,
    d: &mut dyn Decider,
    searcher: Seat,
    owner: Seat,
    filter: &Filter,
    source: ObjId,
) -> Option<Option<ObjId>> {
    if cards::cant_search_library(game, searcher, owner, source) {
        return Some(None);
    }
    let mut library = game.player(owner).library.clone();
    if let Some(n) = cards::search_limit(game, searcher, owner) {
        library.truncate(n);
    }
    let mut shown = library.clone();
    shown.sort_by(|a, b| game.obj(*a).name().cmp(game.obj(*b).name()));
    game.searching = Some((shown, Vec::new()));
    let possible: Vec<ObjId> =
        library.iter().copied().filter(|&c| game.filter_matches(filter, searcher, Some(source), c)).collect();
    let chosen = loop {
        match ask(game, d, searcher, &Query::Cards { objs: possible.clone(), required: false }) {
            Answer::Obj(o) if possible.contains(&o) => break Some(o),
            Answer::Stop => {
                game.searching = None;
                return None;
            }
            Answer::Bool(_) => break None,
            _ => {}
        }
        if d.stopped() {
            game.searching = None;
            return None;
        }
    };
    game.searching = None;
    let sources = game.trigger_sources();
    let fired = game.triggers(sources, |_, _, you, t| matches!(t, Trigger::OpponentSearchesLibrary) && you != searcher);
    game.pending.extend(fired);
    Some(chosen)
}
