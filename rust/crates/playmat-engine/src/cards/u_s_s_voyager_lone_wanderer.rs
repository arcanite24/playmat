//! U.S.S. Voyager, Lone Wanderer: "When U.S.S. Voyager enters, reveal cards from the top of your library until you
//! reveal two land cards. Put those land cards onto the battlefield tapped and the rest on the bottom of your library
//! in a random order."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("USSVoyagerLoneWanderer.USSVoyagerLoneWandererEffect", apply)];

/// Reveals from the top of the library until two land cards are found, puts those lands onto the battlefield tapped,
/// and puts the rest on the bottom of the library in a random order.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    if game.player(you).library.is_empty() {
        return Some(());
    }
    let mut nonlands = Vec::new();
    let mut lands = Vec::new();
    for card in game.player(you).library.iter().copied() {
        if game.has_type(card, CardType::Land) {
            lands.push(card);
            if lands.len() == 2 {
                break;
            }
        } else {
            nonlands.push(card);
        }
    }
    let src = cx.source_id();
    let cur_zcc = game.obj(src).zcc;
    let mut revealed_cards = Vec::with_capacity(nonlands.len() + lands.len());
    for &c in &nonlands {
        revealed_cards.push((c, Zone::Library));
    }
    for &c in &lands {
        revealed_cards.push((c, Zone::Library));
    }
    game.revealed.push(crate::state::Revealed {
        source: src,
        zcc: cur_zcc,
        paren: false,
        cards: revealed_cards,
    });
    for land in lands {
        if game.obj(land).zone == Zone::Library {
            enter_battlefield(game, d, land, you, false);
            if d.stopped() {
                return None;
            }
            if game.obj(land).zone == Zone::Battlefield {
                game.obj_mut(land).tapped = true;
            }
        }
    }
    let rest: Vec<ObjId> = nonlands.into_iter().filter(|&c| game.obj(c).zone == Zone::Library).collect();
    put_on_library(game, d, you, &rest, false, false).then_some(())
}
