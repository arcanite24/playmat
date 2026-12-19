//! Orochi Soul-Reaver: "Whenever one or more creatures you control deal combat damage to a player, create a Treasure
//! token and manifest the top card of that player's library."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("OrochiSoulReaver.OrochiSoulReaverManifestEffect", apply)];

/// Manifests the top card of the targeted player's library under your control.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target_player) = cx.player(0) else {
        return Some(());
    };
    let top: Vec<ObjId> = game.player(target_player).library.iter().take(1).copied().collect();
    if !top.is_empty() {
        manifest(game, d, cx.controller(), &top, false);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
