//! Manabond: "At the beginning of your end step, you may reveal your hand and put all land cards from it onto the
//! battlefield. If you do, discard your hand."

use super::*;
use crate::card::PutCards;

pub const HANDLERS: &[Handler] = &[Handler::effect("Manabond.ManabondEffect", apply)];

/// Reveals your hand, puts all land cards from it onto the battlefield, then discards the rest of your hand.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let hand = game.player(you).hand.clone();
    if !hand.is_empty() {
        let zcc = game.obj(src).zcc;
        let shown: Vec<(ObjId, Zone)> = hand.iter().map(|&c| (c, Zone::Hand)).collect();
        game.revealed.push(crate::state::Revealed { source: src, zcc, paren: false, cards: shown });
    }
    let lands: Vec<ObjId> = hand.into_iter().filter(|&c| game.obj(c).is(CardType::Land)).collect();
    if !lands.is_empty() && !put_cards(game, d, you, &lands, PutCards::Battlefield) {
        return None;
    }
    let remaining = game.player(you).hand.len() as i32;
    if remaining > 0 {
        discard(game, d, you, remaining);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
