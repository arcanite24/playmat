//! Unexpectedly Absent: "Put target nonland permanent into its owner's library just beneath the top X cards of that
//! library."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("UnexpectedlyAbsent.UnexpectedlyAbsentEffect", apply)];

/// Moves the target nonland permanent into its owner's library at position X (0-indexed from the top), clamped to the
/// library's length.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let owner = game.obj(target).owner;
    let position = (cx.item.x.max(0) as usize) + 1;
    game.move_to(target, Zone::Library);
    if !game.obj(target).token && game.obj(target).zone == Zone::Library {
        let lib = &mut game.player_mut(owner).library;
        lib.retain(|&c| c != target);
        let idx = (position - 1).min(lib.len());
        lib.insert(idx, target);
    }
    Some(())
}
