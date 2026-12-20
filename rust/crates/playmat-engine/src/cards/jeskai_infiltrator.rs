//! Jeskai Infiltrator: "Whenever Jeskai Infiltrator deals combat damage to a player, exile it and the top card of
//! your library in a face-down pile, shuffle that pile, then manifest those cards."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("JeskaiInfiltrator.JeskaiInfiltratorEffect", apply)];

/// Exiles this permanent (if it is still on the battlefield) and the top card of its controller's library face down,
/// shuffles the resulting pile, then manifests those cards.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut exiled = Vec::new();
    if cx.source_on_battlefield(game) {
        let src = cx.source_id();
        game.move_to(src, Zone::Exile);
        if game.obj(src).zone == Zone::Exile && !game.obj(src).token {
            game.obj_mut(src).exiled_face_down = true;
            exiled.push(src);
        }
    }
    if let Some(&top) = game.player(you).library.first() {
        game.move_to(top, Zone::Exile);
        if game.obj(top).zone == Zone::Exile {
            game.obj_mut(top).exiled_face_down = true;
            exiled.push(top);
        }
    }
    if exiled.is_empty() {
        return Some(());
    }
    game.rng.shuffle(&mut exiled);
    if log::kept(game) {
        log::inform(game, format!("{} shuffles the face-down pile", log::player(you)));
    }
    manifest(game, d, you, &exiled, false);
    if d.stopped() {
        return None;
    }
    Some(())
}
