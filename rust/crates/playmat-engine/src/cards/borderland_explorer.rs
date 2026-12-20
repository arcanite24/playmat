//! Borderland Explorer: "When Borderland Explorer enters, each player may discard a card. Each player who discarded
//! a card this way may search their library for a basic land card, reveal it, put it into their hand, then shuffle."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BorderlandExplorer.BorderlandExplorerEffect", apply)
    .filters(&["StaticFilters.FILTER_CARD_BASIC_LAND"])];

/// Each player chooses 0 or 1 card to discard, then discards happen together. Each player who discarded may search
/// their library for a basic land card; all searched cards are then revealed, moved to hand, and their libraries
/// shuffled.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    let basic_land = cx.filters.first()?.clone();
    let mut to_discard: Vec<(Seat, Vec<ObjId>)> = Vec::new();
    for i in 0..seats {
        let p = (you + i) % seats;
        if game.player(p).lost {
            continue;
        }
        let hand = game.player(p).hand.clone();
        if hand.is_empty() {
            continue;
        }
        let chosen = choose_cards(game, d, p, &hand, &hand, 0, 1, "discard")?;
        if !chosen.is_empty() {
            to_discard.push((p, chosen));
        }
    }
    let mut discarded_seats: Vec<Seat> = Vec::new();
    for (p, cards) in to_discard {
        let mut any = false;
        for c in cards {
            if game.obj(c).zone == Zone::Hand {
                discard_card(game, p, c);
                any = true;
            }
        }
        if any {
            discarded_seats.push(p);
        }
    }
    if !discarded_seats.is_empty() {
        game.discarded_cards();
    }
    let mut to_reveal: Vec<(Seat, Vec<ObjId>)> = Vec::new();
    for i in 0..seats {
        let p = (you + i) % seats;
        if game.player(p).lost || !discarded_seats.contains(&p) {
            continue;
        }
        let found = search_library(game, d, p, &basic_land, 0, 1, cx.source_id())?;
        if !found.is_empty() {
            to_reveal.push((p, found));
        }
    }
    let zcc = game.obj(cx.source_id()).zcc;
    for i in 0..seats {
        let p = (you + i) % seats;
        if game.player(p).lost {
            continue;
        }
        let Some((_, found)) = to_reveal.iter().find(|(s, _)| *s == p) else {
            continue;
        };
        for &c in found {
            if game.obj(c).zone == Zone::Library {
                game.revealed.push(crate::state::Revealed {
                    source: cx.source_id(),
                    zcc,
                    paren: false,
                    cards: vec![(c, Zone::Library)],
                });
                game.move_to(c, Zone::Hand);
                let mut library = game.player(p).library.clone();
                game.rng.shuffle(&mut library);
                game.player_mut(p).library = library;
            }
        }
    }
    Some(())
}
