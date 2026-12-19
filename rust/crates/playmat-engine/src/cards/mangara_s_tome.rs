//! Mangara's Tome: "When Mangara's Tome enters, search your library for five cards, exile them in a face-down pile,
//! and shuffle that pile. Then shuffle your library."

use super::*;
use crate::card::Filter;

pub const HANDLERS: &[Handler] = &[Handler::effect("MangarasTome.MangarasTomeSearchEffect", apply)];

/// Searches your library for up to five cards, exiles them face down into the source's exile zone, and shuffles your
/// library.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let zcc = game.obj(src).zcc;
    let chosen = search_library(game, d, you, &Filter::of(Vec::new()), 5, 5, src)?;
    for c in chosen {
        if game.obj(c).zone == Zone::Library {
            game.move_to(c, Zone::Exile);
            if game.obj(c).zone == Zone::Exile {
                let o = game.obj_mut(c);
                o.exiled_with = Some((src, zcc));
                o.face_down = true;
                o.exiled_face_down = true;
            }
        }
    }
    let mut library = std::mem::take(&mut game.player_mut(you).library);
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    Some(())
}
