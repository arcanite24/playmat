//! Ignite the Future: "Exile the top three cards of your library. Until the end of your next turn, you may play those
//! cards. If this spell was cast from a graveyard, you may play cards this way without paying their mana costs."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("IgniteTheFuture.IgniteTheFutureEffect", apply)];

/// Exiles the top three cards of the controller's library and makes them playable until the end of their next turn,
/// for free if this spell was cast from a graveyard.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, zcc) = cx.source;
    let from_gy = game.obj(src).cast_from == Some(Zone::Graveyard);
    let top: Vec<ObjId> = game.player(you).library.iter().take(3).copied().collect();
    if top.is_empty() {
        return Some(());
    }
    let until = if game.active == Some(you) { game.turn + game.seats() as u32 } else { game.turn + 1 };
    for c in top {
        game.move_to(c, Zone::Exile);
        if game.obj(c).zone == Zone::Exile {
            let o = game.obj_mut(c);
            o.exiled_with = Some((src, zcc));
            o.may_play = Some((you, until));
            o.may_play_end_step = false;
            o.may_play_while = None;
            o.play_free = from_gy;
            o.cast_only = false;
            game.exiled_for_source.push((src, zcc, c));
        }
    }
    Some(())
}
