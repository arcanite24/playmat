//! Rey: "Whenever Rey enters or leaves the battlefield, reveal the top card of target player's library. You gain life
//! equal to that card's mana value."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Rey.ReyEffect", apply)];

/// Reveals the top card of the targeted player's library and gains life equal to its mana value.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target_player) = cx.player(0) else {
        return Some(());
    };
    let Some(top) = game.player(target_player).library.first().copied() else {
        return Some(());
    };
    let zcc = game.obj(cx.source_id()).zcc;
    game.revealed.push(crate::state::Revealed {
        source: cx.source_id(),
        zcc,
        paren: false,
        cards: vec![(top, Zone::Library)],
    });
    let mv = game.obj(top).def.mana_value() as i32;
    gain_life(game, cx.controller(), mv);
    Some(())
}
