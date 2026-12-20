//! Persecute: "Choose a color. Target player reveals their hand and discards all cards of that color."

use super::*;
use crate::card::{Color, Filter, Pred};

pub const HANDLERS: &[Handler] = &[Handler::effect("Persecute.PersecuteEffect", apply)];

const NAMES: [&str; 5] = ["White", "Blue", "Black", "Red", "Green"];

/// Chooses a color, reveals the target player's hand, and makes them discard every card of that color.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target_player) = cx.player(0) else { return Some(()) };
    let choices: Vec<String> = NAMES.iter().map(|n| (*n).to_string()).collect();
    let q = Query::Choice { message: "Choose color".into(), choices };
    let k = loop {
        match ask(game, d, you, &q) {
            Answer::Text(t) => {
                if let Some(k) = NAMES.iter().position(|n| *n == t) {
                    break k;
                }
            }
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    let color = Color::ALL[k];
    if log::kept(game) {
        log::inform(game, format!("{} chooses {}.", log::player(you), NAMES[k].to_lowercase()));
    }
    let hand = game.player(target_player).hand.clone();
    if !hand.is_empty() {
        let zcc = game.obj(cx.source_id()).zcc;
        let cards = hand.iter().map(|&c| (c, Zone::Hand)).collect();
        game.revealed.push(crate::state::Revealed { source: cx.source_id(), zcc, paren: true, cards });
    }
    let filter = Filter::of(vec![Pred::Color { c: color }]);
    let to_discard: Vec<ObjId> = hand
        .iter()
        .copied()
        .filter(|&c| game.filter_matches(&filter, you, Some(cx.source_id()), c))
        .collect();
    if !to_discard.is_empty() {
        for c in to_discard {
            if game.obj(c).zone == Zone::Hand {
                discard_card(game, target_player, c);
            }
        }
        game.discarded_cards();
    }
    Some(())
}
