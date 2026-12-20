//! The Fourteenth Doctor: "When you cast this spell, reveal the top fourteen cards of your library. Put all Doctor
//! cards revealed this way into your graveyard and the rest on the bottom of your library in a random order."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("TheFourteenthDoctor.TheFourteenthDoctorRevealEffect", apply)];

/// Reveals the top fourteen cards of your library, puts all Doctor cards among them into your graveyard, and puts
/// the rest on the bottom of your library in a random order.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let top: Vec<ObjId> = game.player(you).library.iter().copied().take(14).collect();
    if top.is_empty() {
        return Some(());
    }
    let doctors: Vec<ObjId> = top.iter().copied().filter(|&c| game.has_subtype(c, "Doctor")).collect();
    for card in doctors {
        game.move_to(card, Zone::Graveyard);
    }
    let rest: Vec<ObjId> = top.into_iter().filter(|&c| game.obj(c).zone == Zone::Library).collect();
    if !put_on_library(game, d, you, &rest, false, false) {
        return None;
    }
    Some(())
}
