//! Ramirez DePietro, Pillager: "Whenever one or more Pirates you control deal combat damage to a player, exile the
//! top card of that player's library. You may cast that card for as long as it remains exiled."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("RamirezDePietroPillager.RamirezDePietroPillagerEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0) else { return Some(()) };
    let Some(&card) = game.player(player).library.first() else { return Some(()) };
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone == Zone::Exile {
        let o = game.obj_mut(card);
        o.may_play = Some((cx.controller(), u32::MAX));
        o.may_play_end_step = false;
        o.may_play_while = None;
        o.cast_only = true;
    }
    Some(())
}
