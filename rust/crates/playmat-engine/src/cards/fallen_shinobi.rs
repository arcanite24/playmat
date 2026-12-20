//! Fallen Shinobi: "Whenever Fallen Shinobi deals combat damage to a player, that player exiles the top two cards of
//! their library. Until end of turn, you may play those cards without paying their mana costs."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("FallenShinobi.FallenShinobiEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let Some(target_player) = cx.player(0) else { return Some(()) };
    let top: Vec<ObjId> = game.player(target_player).library.iter().take(2).copied().collect();
    let turn = game.turn;
    for card in top {
        game.move_to(card, Zone::Exile);
        if game.obj(card).zone == Zone::Exile {
            let o = game.obj_mut(card);
            o.may_play = Some((controller, turn));
            o.may_play_end_step = false;
            o.may_play_while = None;
            o.play_free = true;
            o.any_mana = false;
            o.cast_only = false;
        }
    }
    Some(())
}
