//! Preacher: "{T}: Gain control of target creature of an opponent's choice that they control for as long as Preacher
//! remains tapped."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Preacher.PreacherEffect", apply)];

/// Gains control of the targeted creature for as long as Preacher remains tapped.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    let src = cx.source_id();
    if !cx.source_on_battlefield(game) || !game.obj(src).tapped || game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let controller = cx.controller();
    let before = game.obj(target).controller;
    let zcc = game.obj(target).zcc;
    game.control_changes.push(crate::state::ControlChange {
        target,
        zcc,
        to: controller,
        before,
        until: crate::state::ControlUntil::WhileSourceTapped(cx.source.0, cx.source.1),
    });
    if before != controller {
        set_controller(game, target, controller);
    }
    refresh_control(game);
    Some(())
}
