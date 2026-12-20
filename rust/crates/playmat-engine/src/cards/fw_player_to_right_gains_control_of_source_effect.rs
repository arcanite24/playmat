//! `PlayerToRightGainsControlOfSourceEffect`: "the player to your right gains control of {this}"
//! (Hithlain Rope, Bucknard's Everfull Purse).

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PlayerToRightGainsControlOfSourceEffect", apply)];

/// Gives control of the source permanent indefinitely to the active player to the controller's
/// right in turn order (`getPlayersInRange(controller, game, true)` last element).
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let you = cx.controller();
    let n = game.seats();
    let Some(p) = (0..n).map(|i| (you + i) % n).filter(|&s| !game.player(s).lost).last() else {
        return Some(());
    };
    let o = cx.source_id();
    let before = game.obj(o).controller;
    let zcc = game.obj(o).zcc;
    game.control_changes.push(crate::state::ControlChange {
        target: o,
        zcc,
        to: p,
        before,
        until: crate::state::ControlUntil::Forever,
    });
    if before != p {
        set_controller(game, o, p);
    }
    refresh_control(game);
    Some(())
}
