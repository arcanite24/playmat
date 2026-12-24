//! Triumph of Saint Katherine: "Lifelink. Praesidium Protectiva -- When Triumph of Saint Katherine is put into your
//! graveyard from the battlefield, exile it and the top six cards of your library in a face-down pile. If you do,
//! shuffle that pile and put it back on top of your library. Miracle {1}{W}."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect(
    "TriumphOfSaintKatherine.TriumphOfSaintKatherineEffect",
    apply,
)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let mut cards = Vec::new();
    let o = game.obj(src);
    if o.zone == Zone::Graveyard && o.zcc == cx.source.1 + 1 {
        cards.push(src);
    }
    cards.extend(game.player(you).library.iter().take(6).copied());
    if cards.is_empty() {
        return Some(());
    }
    let mut exiled = Vec::new();
    for c in cards {
        game.move_to(c, Zone::Exile);
        if game.obj(c).zone == Zone::Exile {
            let ob = game.obj_mut(c);
            ob.face_down = true;
            ob.exiled_face_down = true;
            exiled.push(c);
        }
    }
    if exiled.is_empty() {
        return Some(());
    }
    game.rng.shuffle(&mut exiled);
    if !put_on_library(game, d, you, &exiled, true, false) {
        return None;
    }
    Some(())
}
