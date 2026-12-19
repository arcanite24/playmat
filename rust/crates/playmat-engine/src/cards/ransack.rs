//! Ransack: "Look at the top five cards of target player's library. Put any number of them on the bottom of that
//! library in any order and the rest on top of the library in any order."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Ransack.RansackEffect", apply)];

/// Target player looks at the top five cards of their library, chooses any number for the bottom in any order, and
/// puts the rest on top in any order.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.player(0) else {
        return Some(());
    };
    let lib = &game.player(target).library;
    let count = lib.len().min(5);
    let top: Vec<ObjId> = lib.iter().copied().take(count).collect();
    if top.is_empty() {
        return Some(());
    }
    let picked = choose_cards(game, d, target, &top, &top, 0, count, "")?;
    let remaining: Vec<ObjId> = top.into_iter().filter(|c| !picked.contains(c)).collect();
    if !put_on_library(game, d, target, &picked, false, true) {
        return None;
    }
    if !put_on_library(game, d, target, &remaining, true, true) {
        return None;
    }
    Some(())
}
