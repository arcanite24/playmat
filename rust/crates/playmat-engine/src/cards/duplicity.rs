//! Duplicity: "When Duplicity enters, exile the top five cards of your library face down."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Duplicity.DuplicityEffect", apply)];

/// Exiles the top five cards of your library face down, linked to Duplicity via `exiled_with`.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let cards: Vec<ObjId> = game.player(you).library.iter().take(5).copied().collect();
    for c in cards {
        game.move_to(c, Zone::Exile);
        if game.obj(c).zone == Zone::Exile {
            let o = game.obj_mut(c);
            o.exiled_with = Some(cx.source);
            o.exiled_face_down = true;
        }
    }
    Some(())
}
