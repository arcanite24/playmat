//! Agency Outfitter: "When Agency Outfitter enters the battlefield, you may search your graveyard, hand, and/or
//! library for a card named Magnifying Glass and/or a card named Thinking Cap and put them onto the battlefield.
//! If you search your library this way, shuffle."

use super::*;
use crate::card::{Filter, Pred};

const GLASS: &str = "Magnifying Glass";
const CAP: &str = "Thinking Cap";

pub const HANDLERS: &[Handler] = &[Handler::effect("AgencyOutfitter.AgencyOutfitterEffect", apply)];

/// Ask whether to search the library first (searching at most one of each name, then shuffling); if either card
/// wasn't found in the library, search hand and graveyard together for the missing card(s); put found cards onto
/// the battlefield.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let mut glass: Option<ObjId> = None;
    let mut cap: Option<ObjId> = None;

    if choose_use(game, d, you, "Search your library?")? {
        let lib_filter = Filter::of(vec![
            Pred::Or { xs: vec![Pred::Name { n: GLASS.into() }, Pred::Name { n: CAP.into() }] },
            Pred::DifferentName,
        ]);
        let found = search_library(game, d, you, &lib_filter, 0, 2, src)?;
        for id in found {
            if game.obj(id).def.name == GLASS {
                glass = Some(id);
            } else if game.obj(id).def.name == CAP {
                cap = Some(id);
            }
        }
        let mut library = game.player(you).library.clone();
        game.rng.shuffle(&mut library);
        game.player_mut(you).library = library;
    }

    if glass.is_none() || cap.is_none() {
        let mut cards = game.player(you).hand.clone();
        cards.extend(game.player(you).graveyard.iter().copied());
        let possible: Vec<ObjId> = cards
            .iter()
            .copied()
            .filter(|c| {
                let name = &game.obj(*c).def.name;
                (glass.is_none() && name == GLASS) || (cap.is_none() && name == CAP)
            })
            .collect();
        if !possible.is_empty() {
            if glass.is_none() && cap.is_none() {
                let mut chosen: Vec<ObjId> = Vec::new();
                loop {
                    let glass_picked = chosen.iter().any(|c| game.obj(*c).def.name == GLASS);
                    let cap_picked = chosen.iter().any(|c| game.obj(*c).def.name == CAP);
                    let left: Vec<ObjId> = possible
                        .iter()
                        .copied()
                        .filter(|c| {
                            !chosen.contains(c)
                                && ((!glass_picked && game.obj(*c).def.name == GLASS)
                                    || (!cap_picked && game.obj(*c).def.name == CAP))
                        })
                        .collect();
                    if left.is_empty() || (glass_picked && cap_picked) {
                        break;
                    }
                    match ask(game, d, you, &Query::Cards { objs: left.clone(), required: false }) {
                        Answer::Obj(o) if chosen.contains(&o) => chosen.retain(|c| *c != o),
                        Answer::Obj(o) if left.contains(&o) => chosen.push(o),
                        Answer::Stop => return None,
                        Answer::Bool(_) => break,
                        _ => {}
                    }
                    if d.stopped() {
                        return None;
                    }
                }
                for id in chosen {
                    if game.obj(id).def.name == GLASS {
                        glass = Some(id);
                    } else if game.obj(id).def.name == CAP {
                        cap = Some(id);
                    }
                }
            } else {
                let chosen = choose_cards(game, d, you, &cards, &possible, 0, 1, "choose")?;
                if let Some(&id) = chosen.first() {
                    if game.obj(id).def.name == GLASS {
                        glass = Some(id);
                    } else if game.obj(id).def.name == CAP {
                        cap = Some(id);
                    }
                }
            }
        }
    }

    let mut found_cards = Vec::new();
    if let Some(id) = glass {
        found_cards.push(id);
    }
    if let Some(id) = cap {
        found_cards.push(id);
    }
    if !found_cards.is_empty() && !put_cards(game, d, you, &found_cards, crate::card::PutCards::Battlefield) {
        return None;
    }
    Some(())
}
