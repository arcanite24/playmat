//! Guff Rewrites History: "For each player, choose target nonenchantment, nonland permanent that player controls.
//! Those permanents' owners shuffle them into their libraries. Each player who controlled one of those permanents
//! exiles cards from the top of their library until they exile a nonland card, then puts the rest on the bottom of
//! their library in a random order. Each player may cast the nonland card they exiled without paying its mana cost."

use super::*;
use std::collections::{HashMap, HashSet};

pub const HANDLERS: &[Handler] = &[Handler::effect("GuffRewritesHistory.GuffRewritesHistoryEffect", apply)];

/// Shuffles each targeted permanent into its owner's library (once per owner), has each controller of one of those
/// permanents exile cards until a nonland card is hit and put the rest on the bottom randomly, then lets each such
/// player cast the nonland card they exiled without paying its mana cost.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    let mut controllers: HashSet<Seat> = HashSet::new();
    let mut to_shuffle: HashMap<Seat, Vec<ObjId>> = HashMap::new();

    for group in cx.legal {
        for t in group {
            if let Target::Obj(perm) = *t {
                if game.obj(perm).zone != Zone::Battlefield {
                    continue;
                }
                let owner = game.obj(perm).owner;
                let controller = game.obj(perm).controller;
                controllers.insert(controller);
                to_shuffle.entry(owner).or_default().push(perm);
            }
        }
    }

    for k in 0..seats {
        let p = (you + k) % seats;
        if let Some(perms) = to_shuffle.get(&p) {
            for &perm in perms {
                if game.obj(perm).zone == Zone::Battlefield {
                    to_library(game, perm, true);
                }
            }
            let mut library = game.player(p).library.clone();
            game.rng.shuffle(&mut library);
            game.player_mut(p).library = library;
        }
    }

    let mut nonlands: HashMap<Seat, ObjId> = HashMap::new();
    let src = cx.source_id();
    let src_zcc = game.obj(src).zcc;
    for k in 0..seats {
        let p = (you + k) % seats;
        if !controllers.contains(&p) {
            continue;
        }
        let mut exiled = Vec::new();
        let mut hit = None;
        for card in game.player(p).library.clone() {
            exiled.push(card);
            if !game.has_type(card, CardType::Land) {
                hit = Some(card);
                break;
            }
        }
        for &c in &exiled {
            if game.obj(c).zone == Zone::Library {
                game.move_to(c, Zone::Exile);
            }
        }
        exiled.retain(|&c| game.obj(c).zone == Zone::Exile);
        if !exiled.is_empty() {
            game.revealed.push(crate::state::Revealed {
                source: src,
                zcc: src_zcc,
                paren: false,
                cards: exiled.iter().map(|&c| (c, Zone::Exile)).collect(),
            });
        }
        if let Some(card) = hit {
            if exiled.contains(&card) {
                nonlands.insert(p, card);
                exiled.retain(|&c| c != card);
            }
        }
        if !exiled.is_empty() && !put_cards(game, d, p, &exiled, crate::card::PutCards::BottomRandom) {
            return None;
        }
    }

    for k in 0..seats {
        let p = (you + k) % seats;
        if let Some(&card) = nonlands.get(&p) {
            if game.obj(card).zone == Zone::Exile {
                super::breaching_dragonstorm::cast_for_free(game, d, p, card, |_, _| true)?;
            }
        }
    }

    Some(())
}
