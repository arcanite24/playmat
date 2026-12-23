//! Archmage Ascension: "At the beginning of each end step, if you drew two or more cards this turn, you may put
//! a quest counter on Archmage Ascension.
//! As long as Archmage Ascension has six or more quest counters on it, if you would draw a card, you may instead
//! search your library for a card, put that card into your hand, then shuffle."

use super::*;
use crate::card::Filter;

pub const HANDLERS: &[Handler] = &[
    Handler::condition("ArchmageAscension.ArchmageAscensionCondition", drew_two_or_more),
    Handler::replacement_d(
        "ArchmageAscension.ArchmageAscensionReplacementEffect",
        &[EventType::DrawCard],
        applies,
        replace_d,
    ),
];

fn drew_two_or_more(game: &Game, you: Seat, _source: ObjId) -> bool {
    game.player(you).drawn >= 2
}

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.kind == EventType::DrawCard
        && ev.player == cx.controller
        && game.obj(cx.source).zone == Zone::Battlefield
        && game.obj(cx.source).counter("quest") >= 6
}

fn shuffle_library(game: &mut Game, seat: Seat) {
    let mut library = game.player(seat).library.clone();
    game.rng.shuffle(&mut library);
    game.player_mut(seat).library = library;
}

fn replace_d(game: &mut Game, d: &mut dyn Decider, cx: &StaticCx, ev: &mut Event) -> Option<bool> {
    let p = ev.player;
    if !choose_use(game, d, p, "Search your library instead of drawing a card?")? {
        return Some(false);
    }
    if !cant_search_library(game, p, p, cx.source) {
        let filter = Filter::of(Vec::new());
        let found = search_library(game, d, p, &filter, 0, 1, cx.source)?;
        if let Some(&card) = found.first() {
            game.move_to(card, Zone::Hand);
        }
    }
    shuffle_library(game, p);
    Some(true)
}
