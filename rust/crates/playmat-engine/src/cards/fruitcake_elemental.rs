//! Fruitcake Elemental: "{3}: Target player gains control of Fruitcake Elemental."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("FruitcakeElemental.FruitcakeElementalEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let Some(new_controller) = cx.player(0) else {
        return Some(());
    };
    let src = cx.source_id();
    let before = game.obj(src).controller;
    game.control_changes.push(crate::state::ControlChange {
        target: src,
        zcc: cx.source.1,
        to: new_controller,
        before,
        until: crate::state::ControlUntil::Forever,
    });
    if before != new_controller {
        set_controller(game, src, new_controller);
    }
    refresh_control(game);
    if log::kept(game) {
        let line = format!("{} is now controlled by {}", log::object(game, src), log::player(new_controller));
        log::inform(game, line);
    }
    Some(())
}
