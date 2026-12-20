//! Knacksaw Clique: "{1}{U}, {Q}: Target opponent exiles the top card of their library. Until end of turn, you may
//! play that card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("KnacksawClique.KnacksawCliqueEffect", apply)];

/// Exiles the top card of the targeted opponent's library and lets the controller play it until end of turn.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(opponent) = cx.player(0) else {
        return Some(());
    };
    let Some(card) = game.player(opponent).library.first().copied() else {
        return Some(());
    };
    let src = cx.source;
    let turn = game.turn;
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone == Zone::Exile {
        let o = game.obj_mut(card);
        o.exiled_with = Some(src);
        o.may_play = Some((cx.controller(), turn));
        o.may_play_end_step = false;
        o.may_play_while = None;
        o.may_play_if = None;
        game.exiled_for_source.push((src.0, src.1, card));
    }
    Some(())
}
