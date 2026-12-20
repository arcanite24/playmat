//! Court of Locthwain: "At the beginning of your upkeep, exile the top card of target opponent's library. You may play
//! that card for as long as it remains exiled, and mana of any type can be spent to cast it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CourtOfLocthwain.CourtOfLocthwainFirstEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(opp) = cx.player(0) else {
        return Some(());
    };
    let Some(card) = game.player(opp).library.first().copied() else {
        return Some(());
    };
    let controller = cx.controller();
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone == Zone::Exile {
        let o = game.obj_mut(card);
        o.exiled_with = Some(cx.source);
        o.may_play = Some((controller, u32::MAX));
        o.may_play_end_step = false;
        o.may_play_while = None;
        o.may_play_if = None;
        o.any_mana = true;
    }
    Some(())
}
