//! Crown of Doom: "{2}: Target player other than Crown of Doom's owner gains control of it. Activate only during your
//! turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CrownOfDoom.CrownOfDoomEffect", apply)];

/// Gives control of Crown of Doom permanently to the targeted player if different from its current controller.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(new_controller) = cx.player(0) else { return Some(()) };
    if you == new_controller || !cx.source_on_battlefield(game) {
        return Some(());
    }
    let o = cx.source_id();
    let before = game.obj(o).controller;
    let zcc = game.obj(o).zcc;
    game.control_changes.push(crate::state::ControlChange {
        target: o,
        zcc,
        to: new_controller,
        before,
        until: crate::state::ControlUntil::Forever,
    });
    if before != new_controller {
        set_controller(game, o, new_controller);
    }
    refresh_control(game);
    Some(())
}
