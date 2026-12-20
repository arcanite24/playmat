//! Proteus Staff: "Put target creature on the bottom of its owner's library. That creature's controller reveals cards
//! from the top of their library until they reveal a creature card. The player puts that card onto the battlefield and
//! the rest on the bottom of their library in any order."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ProteusStaff.ProteusStaffEffect", apply)];

/// Tucks the target creature, puts the controller's next creature card onto the battlefield, and orders the rest below.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let target = cx.obj(0)?;
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let controller = game.obj(target).controller;
    to_library(game, target, false);
    let lib = game.player(controller).library.clone();
    let mut rest = Vec::new();
    for card in lib {
        if game.has_type(card, CardType::Creature) {
            enter_battlefield(game, d, card, controller, false);
            break;
        }
        rest.push(card);
    }
    if !rest.is_empty() {
        let zcc = game.obj(cx.source_id()).zcc;
        let revealed: Vec<(ObjId, Zone)> = rest.iter().map(|&c| (c, Zone::Library)).collect();
        game.revealed.push(crate::state::Revealed {
            source: cx.source_id(),
            zcc,
            paren: false,
            cards: revealed,
        });
    }
    while !rest.is_empty() {
        if rest.len() == 1 {
            let c = rest.remove(0);
            to_library(game, c, false);
        } else {
            let msg = "Select card to put on bottom of your library (last chosen will be on bottom)";
            game.set_card_prompt(msg, &rest);
            let chosen = choose_cards(game, d, controller, &rest, &rest, 1, 1, msg);
            game.card_prompt = None;
            let chosen = chosen?;
            if let Some(&c) = chosen.first() {
                rest.retain(|&x| x != c);
                to_library(game, c, false);
            } else {
                break;
            }
        }
    }
    Some(())
}
