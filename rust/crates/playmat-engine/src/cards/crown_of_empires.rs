//! Crown of Empires: "{3}, {T}: Tap target creature. Gain control of that creature instead if you control artifacts
//! named Scepter of Empires and Throne of Empires."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CrownOfEmpires.CrownOfEmpiresEffect", apply)];

/// Taps the targeted creature, or gains permanent control of it if the controller controls both Scepter of Empires
/// and Throne of Empires.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let you = cx.controller();
    let mut scepter = false;
    let mut throne = false;
    for &id in game.battlefield.iter() {
        let o = game.obj(id);
        if o.phased_out || o.controller != you || o.face_down {
            continue;
        }
        if o.name() == "Scepter of Empires" {
            scepter = true;
        } else if o.name() == "Throne of Empires" {
            throne = true;
        }
        if scepter && throne {
            break;
        }
    }
    if scepter && throne {
        let before = game.obj(target).controller;
        let zcc = game.obj(target).zcc;
        game.control_changes.push(crate::state::ControlChange {
            target,
            zcc,
            to: you,
            before,
            until: crate::state::ControlUntil::Forever,
        });
        if before != you {
            set_controller(game, target, you);
        }
        refresh_control(game);
    } else {
        tap(game, target);
    }
    Some(())
}
