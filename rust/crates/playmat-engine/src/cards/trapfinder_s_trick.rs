//! Trapfinder's Trick: "Target player reveals their hand and discards all Trap cards."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TrapfindersTrick.TrapfindersTrickEffect", apply)];

/// Reveals the targeted player's hand and makes them discard every Trap card in it.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target_player) = cx.player(0) else {
        return Some(());
    };
    let hand = game.player(target_player).hand.clone();
    if !hand.is_empty() {
        let zcc = game.obj(cx.source_id()).zcc;
        let cards = hand.iter().map(|&c| (c, Zone::Hand)).collect();
        game.revealed.push(crate::state::Revealed {
            source: cx.source_id(),
            zcc,
            paren: false,
            cards,
        });
    }
    let traps: Vec<ObjId> = hand.into_iter().filter(|&c| game.has_subtype(c, "Trap")).collect();
    if !traps.is_empty() {
        for c in traps {
            discard_card(game, target_player, c);
        }
        game.discarded_cards();
    }
    Some(())
}
