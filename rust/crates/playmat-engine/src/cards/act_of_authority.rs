//! Act of Authority: "At the beginning of your upkeep, you may exile target artifact or enchantment. If you do, its
//! controller gains control of Act of Authority."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ActOfAuthority.ActOfAuthorityEffect", apply)];

/// Exiles the targeted artifact or enchantment; if exiled, its former controller permanently gains control of Act of
/// Authority while it remains on the battlefield.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let target_controller = game.obj(target).controller;
    game.move_to(target, Zone::Exile);
    if game.obj(target).zone != Zone::Exile {
        return Some(());
    }
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let src = cx.source_id();
    let before = game.obj(src).controller;
    let zcc = game.obj(src).zcc;
    game.control_changes.push(crate::state::ControlChange {
        target: src,
        zcc,
        to: target_controller,
        before,
        until: crate::state::ControlUntil::Forever,
    });
    if before != target_controller {
        set_controller(game, src, target_controller);
    }
    refresh_control(game);
    Some(())
}
