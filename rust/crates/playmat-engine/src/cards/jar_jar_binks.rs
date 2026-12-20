//! Jar Jar Binks: "Jar Jar Binks can't block. When Jar Jar Binks enters, target opponent gains control of it. At the
//! beginning of combat on your turn, tap the creature you control with the highest power. If two or more creatures are
//! tied for the greatest power, you choose one of them."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("JarJarBinks.JarJarBinksEffect", apply)];

/// Gives target opponent permanent control of Jar Jar Binks while it remains the same permanent on the battlefield.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let Some(opponent) = cx.player(0) else { return Some(()) };
    let src = cx.source_id();
    let before = game.obj(src).controller;
    let zcc = game.obj(src).zcc;
    game.control_changes.push(crate::state::ControlChange {
        target: src,
        zcc,
        to: opponent,
        before,
        until: crate::state::ControlUntil::Forever,
    });
    if before != opponent {
        set_controller(game, src, opponent);
    }
    refresh_control(game);
    Some(())
}
