//! Moonring Mirror: "Whenever you draw a card, exile the top card of your library face down."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MoonringMirror.MoonringMirrorExileEffect", apply)];

/// Exiles the top card of the controller's library face down into Moonring Mirror's exile zone.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(card) = game.player(you).library.first().copied() else {
        return Some(());
    };
    let (src, zcc) = cx.source;
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone == Zone::Exile {
        let o = game.obj_mut(card);
        o.exiled_with = Some((src, zcc));
        o.exiled_face_down = true;
        game.exiled_for_source.push((src, zcc, card));
    }
    Some(())
}
