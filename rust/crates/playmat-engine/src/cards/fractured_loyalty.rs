//! Fractured Loyalty: "Whenever enchanted creature becomes the target of a spell or ability, that spell
//! or ability's controller gains control of that creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("FracturedLoyalty.FracturedLoyaltyEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src_obj = game.obj(cx.source_id());
    let attached = if src_obj.zone == Zone::Battlefield && src_obj.zcc == cx.source.1 {
        src_obj.attached_to
    } else {
        src_obj.lki_attached_to
    };
    let Some((target_id, target_zcc)) = attached else {
        return Some(());
    };
    if game.obj(target_id).zone != Zone::Battlefield || game.obj(target_id).zcc != target_zcc {
        return Some(());
    }
    let Some(new_controller) = cx.player(0) else {
        return Some(());
    };
    let before = game.obj(target_id).controller;
    if before != new_controller {
        game.control_changes.push(crate::state::ControlChange {
            target: target_id,
            zcc: target_zcc,
            to: new_controller,
            before,
            until: crate::state::ControlUntil::Forever,
        });
        set_controller(game, target_id, new_controller);
        refresh_control(game);
    }
    Some(())
}
