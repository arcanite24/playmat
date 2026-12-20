//! Zimone, Mystery Unraveler: "Landfall - Whenever a land you control enters, manifest dread if this is the first
//! time this ability has resolved this turn. Otherwise, you may turn a permanent you control face up."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ZimoneMysteryUnraveler.ZimoneMysteryUnravelerEffect", apply)];

/// Lets the controller choose up to one face-down permanent they control and turn it face up.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let candidates: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| game.obj(o).controller == you && game.obj(o).face_down)
        .collect();
    let chosen = choose_cards(game, d, you, &candidates, &candidates, 0, 1, "")?;
    if let Some(&perm) = chosen.first() {
        if game.obj(perm).zone == Zone::Battlefield && game.obj(perm).face_down {
            turn_face_up_by(game, perm, false, you);
        }
    }
    Some(())
}
