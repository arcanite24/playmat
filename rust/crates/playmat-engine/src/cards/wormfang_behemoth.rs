//! Wormfang Behemoth:
//! "When Wormfang Behemoth enters, exile all cards from your hand.
//! When Wormfang Behemoth leaves the battlefield, return the exiled cards to their owner's hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("WormfangBehemoth.WormfangBehemothEffect", apply)];

/// Exiles all cards from the controller's hand into this source's exile zone.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let hand = game.player(cx.controller()).hand.clone();
    if hand.is_empty() {
        return Some(());
    }
    let (src, zcc) = cx.source;
    for c in hand {
        game.move_to(c, Zone::Exile);
        if game.obj(c).zone == Zone::Exile {
            game.exiled_for_source.push((src, zcc, c));
            game.obj_mut(c).exiled_with = Some((src, zcc));
        }
    }
    Some(())
}
