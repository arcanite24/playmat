//! Sifa Grent (-6): "Each opponent exiles the top two cards of their library. Until end of turn, you may play those
//! cards without paying their mana costs."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SifaGrent.SifaGrentExileEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, zcc) = cx.source;
    let turn = game.turn;
    for opp in game.opponents_of(you) {
        let top: Vec<ObjId> = game.player(opp).library.iter().take(2).copied().collect();
        for c in top {
            game.move_to(c, Zone::Exile);
            if game.obj(c).zone == Zone::Exile {
                game.exiled_for_source.push((src, zcc, c));
                let o = game.obj_mut(c);
                o.exiled_with = Some((src, zcc));
                o.may_play = Some((you, turn));
                o.play_free = true;
            }
        }
    }
    Some(())
}
