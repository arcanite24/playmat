//! Worldly Counsel: "Domain - Look at the top X cards of your library, where X is the number of basic land types
//! among lands you control. Put one of those cards into your hand and the rest on the bottom of your library in any
//! order."

use super::*;
use crate::card::{Amount, Value};

pub const HANDLERS: &[Handler] = &[Handler::effect("WorldlyCounsel.WorldlyCounselEffect", apply)];

/// Looks at the top X cards (X = domain count), puts one into hand, and puts the rest on the bottom in any order.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let domain = game.value(&Amount::Of(Value::Domain), you, cx.source_id(), 0).max(0) as usize;
    let cards: Vec<ObjId> = game.player(you).library.iter().take(domain).copied().collect();
    if cards.is_empty() {
        return Some(());
    }
    let zcc = game.obj(cx.source_id()).zcc;
    game.looked_at.push(crate::state::LookedAt {
        viewer: you,
        source: cx.source_id(),
        zcc,
        bare: false,
        cards: cards.clone(),
    });
    if cards.len() == 1 {
        game.move_to(cards[0], Zone::Hand);
        return Some(());
    }
    if let Some(&chosen) = choose_cards(game, d, you, &cards, &cards, 1, 1, "")?.first() {
        game.move_to(chosen, Zone::Hand);
    }
    let rest: Vec<ObjId> = cards.into_iter().filter(|&c| game.obj(c).zone == Zone::Library).collect();
    if !put_on_library(game, d, you, &rest, false, true) {
        return None;
    }
    Some(())
}
