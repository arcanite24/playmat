//! Manifold Insights: "Reveal the top ten cards of your library. Starting with the next opponent in turn order, each
//! opponent chooses a different nonland card from among them. Put the chosen cards into your hand and the rest on the
//! bottom of your library in a random order."

use super::*;
use crate::card::PutCards;

pub const HANDLERS: &[Handler] = &[Handler::effect("ManifoldInsights.ManifoldInsightsEffect", apply)];

/// Reveals the top ten cards, has opponents choose nonland cards to go to your hand (or takes all nonlands if there
/// are at least as many opponents), and puts the rest on the bottom of your library in a random order.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let mut top_lib: Vec<ObjId> = game.player(you).library.iter().take(10).copied().collect();
    if !top_lib.is_empty() {
        let zcc = game.obj(src).zcc;
        let shown: Vec<(ObjId, Zone)> = top_lib.iter().map(|&c| (c, Zone::Library)).collect();
        game.revealed.push(crate::state::Revealed { source: src, zcc, paren: false, cards: shown });
    }
    let seats = game.seats();
    let opps: Vec<Seat> = (1..seats).map(|k| (you + k) % seats).filter(|&p| !game.player(p).lost).collect();
    let nonlands: Vec<ObjId> = top_lib.iter().copied().filter(|&c| !game.obj(c).is(CardType::Land)).collect();
    let mut chosen: Vec<ObjId> = Vec::new();
    if opps.len() >= nonlands.len() {
        top_lib.retain(|c| !nonlands.contains(c));
        chosen.extend(nonlands);
    } else if !nonlands.is_empty() {
        let rule = item_rule(game, cx.item);
        for opp in opps {
            let left: Vec<ObjId> = top_lib.iter().copied().filter(|&c| !game.obj(c).is(CardType::Land)).collect();
            if left.is_empty() {
                break;
            }
            let picked = choose_cards(game, d, opp, &top_lib, &left, 1, 1, &rule)?;
            if let Some(&card) = picked.first() {
                top_lib.retain(|&c| c != card);
                chosen.push(card);
            }
        }
    }
    for c in chosen {
        if game.obj(c).zone == Zone::Library {
            game.move_to(c, Zone::Hand);
        }
    }
    let rest: Vec<ObjId> = top_lib.into_iter().filter(|&c| game.obj(c).zone == Zone::Library).collect();
    if !rest.is_empty() && !put_cards(game, d, you, &rest, PutCards::BottomRandom) {
        return None;
    }
    Some(())
}
