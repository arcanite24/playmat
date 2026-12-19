//! Mirror of Fate: "{T}, Sacrifice Mirror of Fate: Choose up to seven face-up exiled cards you own. Exile all the
//! cards from your library, then put the chosen cards on top of your library."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MirrorOfFate.MirrorOfFateEffect", apply)];

/// Chooses up to seven face-up exiled cards owned by the controller, exiles their library, then puts the chosen cards
/// on top of their library in any order.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let eligible: Vec<ObjId> = game
        .exile
        .iter()
        .copied()
        .filter(|&c| {
            let o = game.obj(c);
            o.zone == Zone::Exile && o.owner == you && !o.token && !o.face_down && !o.exiled_face_down
        })
        .collect();
    let chosen = choose_cards(game, d, you, &eligible, &eligible, 0, 7, "face-up exiled cards you own")?;
    let lib: Vec<ObjId> = game.player(you).library.clone();
    for c in lib {
        game.move_to(c, Zone::Exile);
    }
    let to_top: Vec<ObjId> = chosen
        .into_iter()
        .filter(|&c| game.obj(c).zone == Zone::Exile && !game.obj(c).token)
        .collect();
    if !put_on_library(game, d, you, &to_top, true, true) {
        return None;
    }
    Some(())
}
