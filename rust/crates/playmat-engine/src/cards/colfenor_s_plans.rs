//! Colfenor's Plans: "When Colfenor's Plans enters the battlefield, exile the top seven cards of your library face
//! down."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ColfenorsPlans.ColfenorsPlansExileEffect", apply)];

/// Exiles the top seven cards of your library face down linked to this permanent's exile zone.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let top: Vec<ObjId> = game.player(you).library.iter().take(7).copied().collect();
    for c in top {
        game.move_to(c, Zone::Exile);
        if game.obj(c).zone == Zone::Exile {
            game.exiled_for_source.push((cx.source.0, cx.source.1, c));
            let o = game.obj_mut(c);
            o.exiled_with = Some(cx.source);
            o.exiled_face_down = true;
        }
    }
    Some(())
}
