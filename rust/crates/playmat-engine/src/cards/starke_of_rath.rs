//! Starke of Rath: "{T}: Destroy target artifact or creature. That permanent's controller gains control of Starke of
//! Rath."

use super::*;
use crate::state::{ControlChange, ControlUntil};

pub const HANDLERS: &[Handler] = &[Handler::effect("StarkeOfRath.StarkeOfRathEffect", apply)];

/// Destroys the target artifact or creature, then gives control of Starke of Rath to that permanent's controller
/// permanently (even if the target was not actually destroyed, e.g. indestructible).
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let new_ctrl = game.obj(target).controller;
    destroy(game, target);
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let src = cx.source_id();
    let before = game.obj(src).controller;
    let zcc = game.obj(src).zcc;
    game.control_changes.push(ControlChange {
        target: src,
        zcc,
        to: new_ctrl,
        before,
        until: ControlUntil::Forever,
    });
    if before != new_ctrl {
        set_controller(game, src, new_ctrl);
    }
    refresh_control(game);
    Some(())
}
