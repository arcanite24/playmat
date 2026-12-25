//! Evendo Brushrazer: "Whenever you sacrifice a nontoken permanent, exile the top card of your library. During your
//! turn, as long as you've sacrificed a nontoken permanent this turn, you may play cards exiled with this creature.
//! {T}, Sacrifice a land: Add {R}{R}."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::as_though("EvendoBrushrazer.EvendoBrushrazerEffect", AsThough::Play(play_exiled))];

/// During your turn, after sacrificing a nontoken permanent this turn, you may play cards exiled with this creature
fn play_exiled(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, _face: &CardDef) -> Option<PlayWay> {
    if seat != cx.controller || game.active != Some(seat) || game.obj(id).zone != Zone::Exile {
        return None;
    }
    let src_zcc = game.obj(cx.source).zcc;
    let exiled_here = game.exiled_for_source.iter().any(|&(s, z, c)| s == cx.source && z == src_zcc && c == id);
    if !exiled_here {
        return None;
    }
    // XMage's EvendoBrushrazerEffect negates anyMatch(p -> !p.isToken()), allowing play only when no nontoken
    // permanent has been sacrificed this turn.
    let sacrificed_nontoken = game.watch.sacrificed_objs.iter().any(|&(who, o, _)| who == seat && !game.obj(o).token);
    (!sacrificed_nontoken).then(PlayWay::default)
}
